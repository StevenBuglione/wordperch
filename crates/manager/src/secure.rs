use std::path::Path;
use std::time::Duration;

use wordperch_address_api::program::{Said, Told};
use wordperch_address_api::{KEPT_FILE, Kept, Phase, Reach, Status, Trouble, WANTED_FILE};
use wordperch_manager_api::{
    Check, Code, Condition, Finding, Guide, Need, Note, Problem, Progress, Release, Service, Setup, Tailscale,
};

use crate::install::note;
use crate::record::Installation;
use crate::settings::ADDRESS_FOLDER;
use crate::{ADDRESS_PROGRAM, ADDRESS_SERVICE, ADDRESS_WATCH, Host, Installer, Run, SERVICE};

const LOOK_AGAIN: Duration = Duration::from_secs(2);
const LONGEST_WAIT: Duration = Duration::from_hours(1);
const QUIET: Duration = Duration::from_secs(60);
const SIGNS_OUT: Duration = Duration::from_secs(20);
const RESTARTS: Duration = Duration::from_secs(1);

const MACHINES: &str = "https://login.tailscale.com/admin/machines";

pub(crate) enum Secured {
    Settled,
    TurnedOff,
    Needs(Need),
    GaveUp(Problem),
}

pub(crate) fn left_behind() -> Note {
    let words = format!(
        "This server is signed out of Tailscale and nobody can reach it there. Tailscale keeps it in your list of machines as expired. To remove it from the list, open {MACHINES}"
    );
    note(words, None, true)
}

fn said(trouble: Trouble) -> &'static str {
    match trouble {
        Trouble::ServiceUnreachable => "Tailscale doesn't answer.",
        Trouble::SignInEnded => "The Tailscale sign-in has ended.",
        Trouble::DeviceRemoved => "This server was removed from the Tailscale account.",
        Trouble::CertificateLimited => "Let's Encrypt gives this name no more certificates for now.",
        Trouble::CertificateFailed => "The certificate couldn't be made.",
        Trouble::NameNotFound => "The new address isn't known on the internet yet.",
        Trouble::ProgramStopped => "The part of WordPerch that makes the secure address stopped.",
        Trouble::NotKept => "The Tailscale sign-in couldn't be saved.",
    }
}

fn wrong(trouble: Trouble) -> Problem {
    Problem::new(trouble.into(), said(trouble))
}

fn need(phase: Phase, link: &str) -> Need {
    let reason = match phase {
        Phase::ApprovePublic => {
            "Allow the public address in Tailscale. Without it, only your own devices reach the server."
        }
        Phase::Approve => "Allow this server in Tailscale. It asks once for each step that is still off.",
        Phase::Off
        | Phase::Starting
        | Phase::SignIn
        | Phase::Certificate
        | Phase::Checking
        | Phase::Ready
        | Phase::Trouble => "Sign in to Tailscale, or make a free account, and allow this server there.",
    };
    Need {
        reason: reason.to_owned(),
        link: link.to_owned(),
        holds_code: false,
        expires_at: None,
        phone: false,
        qr: None,
        qr_picture: None,
        code: None,
    }
}

struct Following<'a> {
    guide: &'a dyn Guide,
    waits: bool,
    quiet: Duration,
    told: Option<Phase>,
    shown: Option<Need>,
}

impl Following<'_> {
    fn hears(&mut self, said: Result<Status, Problem>) -> Option<Secured> {
        let status = match said {
            Ok(status) => status,
            Err(problem) => {
                self.quiet += LOOK_AGAIN;
                return (self.quiet > QUIET).then_some(Secured::GaveUp(problem));
            }
        };
        self.quiet = Duration::ZERO;
        if let Some(trouble) = status.trouble {
            return Some(Secured::GaveUp(wrong(trouble)));
        }
        if self.told.replace(status.phase) != Some(status.phase) {
            self.guide.told(&Progress::securing(status.phase));
        }
        if status.phase == Phase::Ready {
            return Some(Secured::Settled);
        }
        let link = status.link?;
        if self.shown.as_ref().is_some_and(|need| need.link == link) {
            return None;
        }
        let need = need(status.phase, &link);
        if !self.waits {
            return Some(Secured::Needs(need));
        }
        self.guide.needs(&need);
        self.shown = Some(need);
        None
    }
}

impl<H: Host> Installer<H> {
    pub(crate) fn makes_addresses(&self, release: &Release) -> bool {
        self.place.release(&release.name).join(ADDRESS_PROGRAM).is_file()
    }

    fn kept(&self, record: &Installation) -> Option<Kept> {
        let release = self.current(record).ok()?;
        if !self.makes_addresses(&release) {
            return None;
        }
        Kept::read(&std::fs::read_to_string(self.place.address().join(KEPT_FILE)).ok()?)
    }

    pub(crate) fn kept_origin(&self, record: &Installation) -> Option<String> {
        self.kept(record)?.in_use().map(str::to_owned)
    }

    pub(crate) fn needs_the_tailscale_app(&self, record: &Installation) -> Result<bool, Problem> {
        let private = |kept: &Kept| kept.in_use().is_some() && kept.reach == Some(Reach::Private);
        Ok(self.own_origin()?.is_none() && self.kept(record).as_ref().is_some_and(private))
    }

    fn ask_about_address(&self, asks: &Said) -> Result<Status, Problem> {
        let silent = |why: &str| {
            Problem::new(
                Code::ServerNotReady,
                format!("The server doesn't say how its address is doing: {why}."),
            )
        };
        match self.host.about_address(&self.place.address(), asks) {
            Ok(Told::Status(status)) => Ok(status),
            Ok(Told::Refused(refusal)) => Err(Problem::new(refusal.into(), "The server didn't change its address.")),
            Ok(_) => Err(silent("its answer can't be read")),
            Err(error) => Err(silent(&error.to_string())),
        }
    }

    pub(crate) fn revive_address(&self) {
        let holds = matches!(self.host.state(ADDRESS_SERVICE), Service::Running | Service::Starting);
        if self.place.address().join(WANTED_FILE).exists() && !holds {
            drop(self.host.start(ADDRESS_SERVICE));
        }
        drop(self.host.start(ADDRESS_WATCH));
    }

    pub(crate) fn set_reach(&self, request: &Setup, guide: &dyn Guide) -> Result<Secured, Problem> {
        let record = self.installed()?;
        let release = self.current(&record)?;
        let asked = request.tailscale;
        let turns_on = asked.is_some_and(|asked| asked.reach().is_some());
        if self.own_origin()?.is_some() {
            return if turns_on {
                Err(Problem::new(Code::AddressExists, "This server already has an address."))
            } else {
                Ok(Secured::Settled)
            };
        }
        if !self.makes_addresses(&release) {
            return if turns_on {
                Err(Problem::new(
                    Code::AddressNotOffered,
                    "This server can't make a secure address.",
                ))
            } else {
                Ok(Secured::Settled)
            };
        }
        let before = match self.ask_about_address(&Said::Status) {
            Ok(before) => before,
            Err(problem) if asked.is_some() => return Err(problem),
            Err(_) => return Ok(Secured::Settled),
        };
        let wanted = match asked {
            Some(asked) => asked.reach(),
            None => before.reach.or_else(|| guide.tailscale().and_then(Tailscale::reach)),
        };
        if wanted.is_none() {
            if before.reach.is_some() {
                self.ask_about_address(&Said::Turn { reach: None })?;
                self.settle_down(&record, &release)?;
                return Ok(Secured::TurnedOff);
            }
            return Ok(Secured::Settled);
        }
        let same = before.reach == wanted;
        if same && before.phase == Phase::Ready && !before.ends_soon(crate::now()) {
            return Ok(Secured::Settled);
        }
        if !same || matches!(before.phase, Phase::Ready | Phase::Trouble | Phase::Off) {
            self.ask_about_address(&Said::Turn { reach: wanted })?;
        }
        self.write_units()?;
        self.revive_address();
        self.follow(request, guide, &record, &release)
    }

    fn settle_down(&self, record: &Installation, release: &Release) -> Result<(), Problem> {
        self.host.pause(RESTARTS);
        self.become_ready(record, release)
            .map_err(|why| crate::install::not_ready(&why))
    }

    fn follow(
        &self,
        request: &Setup,
        guide: &dyn Guide,
        record: &Installation,
        release: &Release,
    ) -> Result<Secured, Problem> {
        let mut following = Following {
            guide,
            waits: request.waits,
            quiet: Duration::ZERO,
            told: None,
            shown: None,
        };
        let mut waited = Duration::ZERO;
        let mut end = None;
        while end.is_none() && waited < LONGEST_WAIT {
            end = following.hears(self.ask_about_address(&Said::Status));
            if end.is_none() {
                self.host.pause(LOOK_AGAIN);
                waited += LOOK_AGAIN;
            }
        }
        if matches!(end, Some(Secured::Settled)) {
            self.settle_down(record, release)?;
        }
        let missed = || Secured::GaveUp(wrong(Trouble::ServiceUnreachable));
        Ok(end.unwrap_or_else(|| following.shown.map_or_else(missed, Secured::Needs)))
    }

    pub(crate) fn address_note(&self) -> Option<Note> {
        let status = self.ask_about_address(&Said::Status).ok()?;
        let problem = wrong(status.trouble?);
        Some(note(
            format!("{} {}", problem.message, problem.cause),
            problem.fix.as_deref(),
            problem.needs_person,
        ))
    }

    pub(crate) fn address_finding(&self, record: &Installation, running: bool) -> Result<Option<Finding>, Problem> {
        let Some(kept) = self.kept(record).filter(|kept| kept.reach.is_some()) else {
            return Ok(None);
        };
        if self.own_origin()?.is_some() {
            return Ok(None);
        }
        let status = match self.ask_about_address(&Said::Status) {
            Ok(status) if running => status,
            _ => {
                let message = "Not checked, because it needs a running server.";
                return Ok(Some(Finding::unknown(Check::Address, message)));
            }
        };
        let origin = kept.in_use().unwrap_or("The secure address");
        Ok(Some(if let Some(trouble) = status.trouble {
            Finding::broken(Check::Address, wrong(trouble))
        } else if let Some((_, days)) = status.ending(crate::now()) {
            let when = match days {
                0 => "today".to_owned(),
                1 => "in 1 day".to_owned(),
                days => format!("in {days} days"),
            };
            let message = format!("The Tailscale sign-in ends {when}.");
            Finding::notice(Check::Address, Problem::new(Code::TailscaleSignInEnds, message))
        } else if status.phase == Phase::Ready {
            Finding::good(Check::Address, format!("{origin} is ready."))
        } else if status.phase.waits_for_person() {
            let problem = Problem::new(
                Code::AddressNotSecure,
                "Someone still has to allow the server in Tailscale.",
            );
            Finding::notice(Check::Address, problem)
        } else {
            Finding {
                condition: Condition::Unknown,
                ..Finding::good(Check::Address, "The secure address is being set up.")
            }
        }))
    }

    pub(crate) fn sign_out(&self) -> Option<Note> {
        if !self.place.address().join(WANTED_FILE).exists() {
            return None;
        }
        let told = self.ask_about_address(&Said::Turn { reach: None }).is_ok();
        let holds = || matches!(self.host.state(ADDRESS_SERVICE), Service::Running | Service::Starting);
        let mut waited = Duration::ZERO;
        while told && holds() && waited < SIGNS_OUT {
            self.host.pause(LOOK_AGAIN);
            waited += LOOK_AGAIN;
        }
        Some(if told && !holds() {
            left_behind()
        } else {
            let words =
                format!("This server may still be signed in to your Tailscale account. Remove it at {MACHINES}");
            note(words, None, true)
        })
    }

    pub fn holding_address(&self) -> Result<Run, Problem> {
        let release = self.current(&self.installed()?)?;
        if !self.makes_addresses(&release) {
            return Err(Problem::new(
                Code::AddressNotOffered,
                "This version can't make a secure address.",
            ));
        }
        let own = self.place.release(&release.name);
        Ok(Run {
            program: own.join(ADDRESS_PROGRAM),
            args: Vec::new(),
            environment: vec![
                (ADDRESS_FOLDER.to_owned(), self.place.address().into()),
                (
                    "SSL_CERT_FILE".to_owned(),
                    own.join("share/wordperch/ca-certificates.crt").into(),
                ),
            ],
            apart: true,
        })
    }

    pub fn renew_services(&self) -> Result<(), Problem> {
        self.installed()?;
        self.write_units()?;
        if self.host.state(SERVICE) == Service::Running {
            self.revive_address();
            self.hear_requests();
        }
        Ok(())
    }
}

pub(crate) fn renewal(program: &Path, root: &Path) -> Run {
    Run {
        program: program.to_owned(),
        args: vec!["--folder".into(), root.into(), "renew-services".into()],
        environment: Vec::new(),
        apart: false,
    }
}
