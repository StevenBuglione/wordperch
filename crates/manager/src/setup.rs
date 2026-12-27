use std::path::Path;
use std::time::Duration;

use wordperch_manager_api::{
    Books, BooksAnswer, Bundle, Change, Code, Guide, Install, Kind, LibraryState, Need, Outcome, Part, PartFound,
    PartState, Problem, Progress, Service, Setup, SetupFacts, SetupState, Shelves, Start, Step, Tailscale, Wanted,
    Watch,
};

use crate::connect::phone_reads;
use crate::files::write_whole;
use crate::install::note;
use crate::secure::Secured;
use crate::{Host, Installer, SERVICE, failed, shelves};

const LOOK_AGAIN: Duration = Duration::from_secs(2);
const LONGEST_WAIT: Duration = Duration::from_hours(1);
const ORIGIN: &str = "WORDPERCH_PUBLIC_ORIGIN";
const ACCOUNT: &str =
    "Create your account on this server. Whoever opens this link first owns the server, so only you should open it.";
const SIGN_IN: &str = "Open your server and finish creating your account.";
const WITH_TAILSCALE: &str = " On a phone, first install the Tailscale app and sign in there with the same account.";
const BOOKS: &str = "Choose your books. Sign in, then add book files, a folder on the server or Kavita.";

struct AsSetup<'a>(&'a dyn Guide);

impl Watch for AsSetup<'_> {
    fn told(&self, progress: &Progress) {
        self.0.told(&Progress::of(Kind::Setup, progress.step));
    }
}

fn found(part: Part, state: PartState, message: impl Into<String>) -> PartFound {
    PartFound {
        part,
        state,
        message: message.into(),
    }
}

fn counted(books: usize, audiobooks: bool) -> String {
    let said = match books {
        0 if audiobooks => return "audiobooks".to_owned(),
        0 => "no books yet".to_owned(),
        1 => "1 book".to_owned(),
        many => format!("{many} books"),
    };
    if audiobooks {
        format!("{said} and audiobooks")
    } else {
        said
    }
}

pub(crate) fn origin(address: &str) -> Option<String> {
    let url = reqwest::Url::parse(address).ok()?;
    let plain = url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && ["/", "/reader/", "/reader"].contains(&url.path())
        && url.query().is_none()
        && url.fragment().is_none();
    let origin = url.origin().ascii_serialization();
    (plain && phone_reads(&format!("{origin}/reader/"))).then_some(origin)
}

impl<H: Host> Installer<H> {
    pub(crate) fn guide_setup(&self, request: &Setup, guide: &dyn Guide) -> Result<SetupState, Problem> {
        let wanted = request
            .address
            .as_deref()
            .map(|address| {
                origin(address)
                    .ok_or_else(|| Problem::new(Code::AddressRefused, "WordPerch can't use the address you gave it."))
            })
            .transpose()?;
        let mut state = SetupState {
            folder: self.place.shown(),
            address: None,
            finished: false,
            parts: Vec::new(),
            person: None,
            shelves: None,
            notes: Vec::new(),
        };
        let runs = self.make_it_run(request, guide, &mut state)?;
        let look = || Shelves {
            folders: request
                .look_in
                .as_deref()
                .map_or_else(Vec::new, |home| shelves::with_books(home, self.place.root())),
            kavita: self.host.kavita(),
        };
        if request.dry_run {
            self.plan(request, runs, wanted.as_deref(), look, &mut state)?;
            return Ok(state);
        }
        if let Some(origin) = &wanted {
            guide.told(&Progress::of(Kind::Setup, Step::Address));
            self.answer_at(origin)?;
        }
        let mut added = None;
        if let Some(books) = &request.books {
            added = self.set_books(books)?;
        }
        match self.set_reach(request, guide)? {
            Secured::Settled => {}
            Secured::TurnedOff => state.notes.push(crate::secure::left_behind()),
            Secured::GaveUp(problem) => {
                let message = format!(
                    "{} {} Until then the server works on this computer.",
                    problem.message, problem.cause
                );
                state
                    .notes
                    .push(note(message, problem.fix.as_deref(), problem.needs_person));
            }
            Secured::Needs(need) => {
                self.describe(&self.facts()?, added, &mut state)?;
                for part in state.parts.iter_mut().filter(|part| part.part == Part::Address) {
                    *part = found(Part::Address, PartState::Waiting, need.reason.clone());
                }
                state.finished = false;
                state.person = Some(need);
                return Ok(state);
            }
        }
        guide.told(&Progress::of(Kind::Setup, Step::Books));
        let mut facts = self.facts()?;
        if request.books.is_none() && facts.library == LibraryState::Missing {
            let seen = look();
            if let Some(books) = guide.books(&seen) {
                added = self.set_books(&books)?;
                facts = self.facts()?;
            }
            state.shelves = Some(seen);
        }
        if !facts.is_done() {
            guide.told(&Progress::of(Kind::Setup, Step::Person));
            (facts, state.person) = self.wait_for_person(request, guide, facts)?;
        }
        self.describe(&facts, added, &mut state)?;
        Ok(state)
    }

    fn install_for(&self, request: &Setup, watch: &dyn Watch) -> Result<Change, Problem> {
        let install = |bundle: Bundle| Install {
            bundle: Bundle {
                dry_run: request.dry_run,
                ..bundle
            },
            port: request.port,
            key: request.key.clone(),
            start: true,
        };
        if let Some(bundle) = &request.bundle {
            return self.install_bundle(&install(bundle.clone()), watch);
        }
        if request.releases.is_none() && request.key.is_none() && crate::keys::trusted(None).is_empty() {
            return Err(self.not_installed().fixed_by("wordperch setup --file <bundle>"));
        }
        let wanted = Wanted {
            from: request.releases.clone(),
            version: None,
            key: request.key.clone(),
        };
        self.install_published(&wanted, &install(Bundle::default()), watch)
    }

    fn make_it_run(&self, request: &Setup, guide: &dyn Guide, state: &mut SetupState) -> Result<bool, Problem> {
        let watch = AsSetup(guide);
        let Some(record) = self.record()?.filter(|record| record.complete) else {
            let change = self.install_for(request, &watch)?;
            state.notes.extend(
                change
                    .notes
                    .into_iter()
                    .filter(|note| note.fix.as_deref() != Some("wordperch setup")),
            );
            if request.dry_run {
                state
                    .parts
                    .push(found(Part::Server, PartState::Planned, change.plan.join(". ")));
            }
            return Ok(false);
        };
        let release = self.current(&record)?;
        let moves = request.port.is_some_and(|port| port != record.port);
        let ready = self.host.state(SERVICE) == Service::Running
            && self
                .host
                .ready(&self.expected(&release, self.local_address(&record)?)?)
                .is_ok();
        if (moves || !ready) && !request.dry_run {
            guide.told(&Progress::of(Kind::Setup, Step::Start));
            let started = self.start_server(Start {
                port: request.port,
                dry_run: false,
            })?;
            if started.outcome == Outcome::AlreadyRunning {
                self.become_ready(&record, &release)
                    .map_err(|why| crate::install::not_ready(&why))?;
            }
        }
        Ok(ready && !moves)
    }

    fn plan(
        &self,
        request: &Setup,
        runs: bool,
        origin: Option<&str>,
        look: impl Fn() -> Shelves,
        state: &mut SetupState,
    ) -> Result<(), Problem> {
        let installed = self.record()?.filter(|record| record.complete);
        if let Some(record) = &installed {
            state.address = Some(self.address(record)?);
            state.parts.push(if runs {
                found(Part::Server, PartState::Done, "The server is running.")
            } else {
                found(Part::Server, PartState::Planned, "Start the server.")
            });
        }
        if let Some(origin) = origin {
            state
                .parts
                .push(found(Part::Address, PartState::Planned, format!("Answer at {origin}.")));
        }
        if let Some(reach) = request.tailscale {
            let message = match reach {
                Tailscale::MyDevices => "Make a secure address with your Tailscale account, for your own devices.",
                Tailscale::Family => {
                    "Make a secure address with your Tailscale account that anyone on the internet can reach."
                }
                Tailscale::Off => "Turn off the address made with Tailscale.",
            };
            state.parts.push(found(Part::Address, PartState::Planned, message));
        }
        let facts = installed.map(|_| self.facts()).transpose()?;
        let library = facts.as_ref().map_or(LibraryState::Missing, |facts| facts.library);
        let books = match (&request.books, library) {
            (Some(Books::Folder(folder)), _) => found(
                Part::Books,
                PartState::Planned,
                format!("Read the books in {}.", folder.display()),
            ),
            (Some(Books::Later), _) | (None, LibraryState::Later) => {
                found(Part::Books, PartState::Later, "Books are left for later.")
            }
            (None, LibraryState::Connected) => found(Part::Books, PartState::Done, "A library is connected."),
            (None, LibraryState::Missing) => {
                state.shelves = Some(look());
                found(Part::Books, PartState::Waiting, "Choose where your books are.")
            }
        };
        state.parts.push(books);
        let owned = facts.is_some_and(|facts| facts.owner && facts.account);
        state.finished = runs && owned && library != LibraryState::Missing;
        state.parts.push(if owned {
            found(Part::Owner, PartState::Done, "The server has an owner.")
        } else {
            found(
                Part::Owner,
                PartState::Planned,
                "Show a link and wait until you have created your account.",
            )
        });
        Ok(())
    }

    fn facts(&self) -> Result<SetupFacts, Problem> {
        let said = self.ask(&["admin", "setup"])?;
        serde_json::from_str(&said).map_err(|_| {
            Problem::new(
                Code::ServerCheckFailed,
                "The installed version is older than this setup, or gave an answer it can't read.",
            )
        })
    }

    fn set_books(&self, books: &Books) -> Result<Option<String>, Problem> {
        let folder = match books {
            Books::Later => return self.ask(&["admin", "books-later"]).map(|_| None),
            Books::Folder(folder) => folder,
        };
        let shown = folder.to_str().ok_or_else(|| {
            Problem::new(
                Code::BooksRefused,
                format!("{} has a name WordPerch can't use.", folder.display()),
            )
        })?;
        let said = self.ask(&["admin", "books", shown])?;
        match serde_json::from_str(&said).map_err(|error| crate::record::unreadable("the server's answer", &error))? {
            BooksAnswer::Added {
                name,
                books,
                audiobooks,
            } => Ok(Some(format!(
                "{name} is connected, with {}. They appear within a few minutes.",
                counted(books, audiobooks)
            ))),
            BooksAnswer::Already { name } => Ok(Some(format!("{name} is connected."))),
            BooksAnswer::Refused(problem) => Err(problem),
        }
    }

    fn answer_at(&self, origin: &str) -> Result<(), Problem> {
        let settings = self.settings()?;
        let set = settings.iter().rev().find(|(name, _)| name == ORIGIN);
        if set.is_some_and(|(_, value)| value.trim_end_matches('/') == origin) {
            return Ok(());
        }
        let _lock = self.alone(&())?;
        let record = self.installed()?;
        let release = self.current(&record)?;
        let path = self.place.settings();
        let doing = |error: &std::io::Error| failed("save the address in settings.env", error);
        let before = match std::fs::read_to_string(&path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            read => Some(read.map_err(|error| doing(&error))?),
        };
        let kept = before.as_deref().unwrap_or_default();
        write_settings(&path, &with_origin(kept, origin)).map_err(|error| doing(&error))?;
        self.host.stop(SERVICE)?;
        let Err(why) = self.start_and_check(&record, &release) else {
            return Ok(());
        };
        match &before {
            Some(before) => write_settings(&path, before),
            None => crate::files::remove_file(&path),
        }
        .map_err(|error| doing(&error))?;
        self.host.stop(SERVICE)?;
        drop(self.start_and_check(&record, &release));
        Err(Problem::new(
            Code::ServerNotReady,
            format!("The server didn't start with the address {origin}, so the one before is back: {why}."),
        ))
    }

    fn need(&self, facts: &SetupFacts) -> Result<Need, Problem> {
        let connection = self.make_link()?;
        let reason = if connection.needs_owner {
            ACCOUNT
        } else if facts.account {
            BOOKS
        } else {
            SIGN_IN
        };
        let on_a_phone = if self.needs_the_tailscale_app(&self.installed()?)? {
            WITH_TAILSCALE
        } else {
            ""
        };
        Ok(Need {
            reason: format!("{reason}{on_a_phone}"),
            link: connection.link,
            holds_code: connection.needs_owner,
            expires_at: connection.expires_at,
            phone: connection.phone,
            qr: None,
            qr_picture: None,
            code: None,
        })
    }

    fn wait_for_person(
        &self,
        request: &Setup,
        guide: &dyn Guide,
        mut facts: SetupFacts,
    ) -> Result<(SetupFacts, Option<Need>), Problem> {
        if !request.waits {
            let need = self.need(&facts)?;
            return Ok((facts, Some(need)));
        }
        let has_a_link = !request.watched && facts.code_until.is_some();
        let mut shown = if has_a_link {
            None
        } else {
            let need = self.need(&facts)?;
            guide.needs(&need);
            Some(need)
        };
        let mut waited = Duration::ZERO;
        while waited < LONGEST_WAIT {
            self.host.pause(LOOK_AGAIN);
            waited += LOOK_AGAIN;
            facts = self.facts()?;
            if facts.is_done() {
                return Ok((facts, None));
            }
            if facts.owner {
                shown = shown.filter(|need| !need.holds_code);
                continue;
            }
            if facts.code_until.is_some() {
                continue;
            }
            let need = self.need(&facts)?;
            if !request.watched {
                return Ok((facts, Some(need)));
            }
            guide.needs(&need);
            shown = Some(need);
        }
        let need = match shown {
            Some(need) => need,
            None => self.need(&facts)?,
        };
        Ok((facts, Some(need)))
    }

    fn describe(&self, facts: &SetupFacts, added: Option<String>, state: &mut SetupState) -> Result<(), Problem> {
        let record = self.installed()?;
        let address = self.address(&record)?;
        let secure = address.starts_with("https://");
        state.parts = vec![
            found(Part::Server, PartState::Done, "The server is running."),
            if secure {
                found(Part::Address, PartState::Done, format!("People use {address}"))
            } else {
                found(
                    Part::Address,
                    PartState::Later,
                    "The server has no secure address yet, so it works in a browser on this computer and not in the phone app. Give it one with wordperch setup.",
                )
            },
            match facts.library {
                LibraryState::Connected => found(
                    Part::Books,
                    PartState::Done,
                    added.unwrap_or_else(|| "A library is connected.".to_owned()),
                ),
                LibraryState::Later => found(Part::Books, PartState::Later, "Books are left for later."),
                LibraryState::Missing => found(
                    Part::Books,
                    PartState::Waiting,
                    "No books yet. Choose them in the app, or run wordperch setup --books <folder> or --books-later.",
                ),
            },
            if facts.owner && facts.account {
                found(Part::Owner, PartState::Done, "The server has an owner.")
            } else {
                found(Part::Owner, PartState::Waiting, "Nobody has an account here yet.")
            },
        ];
        if facts.library != LibraryState::Missing {
            state.shelves = None;
        }
        state.finished = facts.is_done();
        state.address = Some(address);
        Ok(())
    }
}

fn write_settings(path: &Path, text: &str) -> std::io::Result<()> {
    write_whole(path, text.as_bytes(), 0o600)
}

fn with_origin(text: &str, origin: &str) -> String {
    let sets_it = |line: &&str| line.split_once('=').is_some_and(|(name, _)| name.trim() == ORIGIN);
    let mut kept: Vec<&str> = text.lines().filter(|line| !sets_it(line)).collect();
    let line = format!("{ORIGIN}={origin}");
    kept.push(&line);
    kept.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_secure_address_the_phone_app_can_read_is_taken() {
        for (given, taken) in [
            ("https://books.example.com", "https://books.example.com"),
            ("https://books.example.com/", "https://books.example.com"),
            (
                "https://Books.example.com:8443/reader/",
                "https://books.example.com:8443",
            ),
            ("https://books.example.com:443", "https://books.example.com"),
        ] {
            assert_eq!(origin(given).as_deref(), Some(taken), "{given}");
        }
        for refused in [
            "http://books.example.com",
            "books.example.com",
            "https://",
            "https://ada:secret@books.example.com",
            "https://books.example.com/library",
            "https://books.example.com/?x=1",
            "https://books.example.com/#/setup?code=x",
            "https://books_1.example.com",
            "",
        ] {
            assert_eq!(origin(refused), None, "{refused}");
        }
    }

    #[test]
    fn a_new_address_leaves_every_other_line_alone() {
        let before = "# mine\nWORDPERCH_LOG=debug\n\nWORDPERCH_PUBLIC_ORIGIN = https://old.example.com\n";
        assert_eq!(
            with_origin(before, "https://new.example.com"),
            "# mine\nWORDPERCH_LOG=debug\n\nWORDPERCH_PUBLIC_ORIGIN=https://new.example.com\n"
        );
        assert_eq!(with_origin("", "https://a.b"), "WORDPERCH_PUBLIC_ORIGIN=https://a.b\n");
    }
}
