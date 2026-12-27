use std::cell::Cell;
use std::io::{self, BufRead as _, IsTerminal as _, Write as _};
use std::path::{Path, PathBuf};

use wordperch_address_api::program::is_link;
use wordperch_manager_api::{Asked, Books, Guide, Need, Progress, Shelves, Tailscale, Watch};

use crate::picture::Picture;
use crate::picture_file::Purpose;
use crate::words;

const WIDTH: u8 = 20;

pub(crate) struct Teller {
    json: bool,
    live: bool,
    asks: bool,
    drawn: Cell<bool>,
}

impl Teller {
    pub(crate) fn new(json: bool) -> Self {
        let live = !json && io::stderr().is_terminal();
        Self {
            json,
            live,
            asks: live && io::stdin().is_terminal(),
            drawn: Cell::new(false),
        }
    }

    pub(crate) fn is_watched(&self) -> bool {
        !self.json
    }

    pub(crate) fn finish(&self) {
        if self.drawn.take() {
            drop(write!(io::stderr(), "\r\u{1b}[2K"));
        }
    }
}

impl Drop for Teller {
    fn drop(&mut self) {
        self.finish();
    }
}

fn bar(progress: &Progress) -> String {
    let full = usize::from(progress.percent.min(100) / (100 / WIDTH));
    let empty = usize::from(WIDTH) - full;
    format!(
        "[{}{}] {:>3}%  {}",
        "#".repeat(full),
        "-".repeat(empty),
        progress.percent,
        progress.message
    )
}

impl Watch for Teller {
    fn told(&self, progress: &Progress) {
        let mut out = io::stderr();
        let written = if self.json {
            writeln!(out, "{}", serde_json::to_string(progress).unwrap_or_default())
        } else if self.live {
            self.drawn.set(true);
            write!(out, "\r\u{1b}[2K{}", bar(progress))
        } else {
            writeln!(out, "{}...", progress.message)
        };
        drop(written.and_then(|()| out.flush()));
    }
}

impl Teller {
    pub(crate) fn with_code(&self, need: &Need) -> Need {
        if need.phone || is_link(&need.link) {
            self.pictured(Purpose::Setup, need)
        } else {
            Purpose::Setup.forget();
            need.clone()
        }
    }

    pub(crate) fn for_admin(&self, need: &Need) -> Need {
        self.pictured(Purpose::Agent, need)
    }

    fn pictured(&self, purpose: Purpose, need: &Need) -> Need {
        let picture = self.json.then(|| Picture::of(&need.link)).flatten();
        Need {
            qr: picture.as_ref().map(Picture::text),
            qr_picture: picture.and_then(|picture| purpose.keep(&picture, need.expires_at)),
            ..need.clone()
        }
    }

    pub(crate) fn asks_admin(&self, need: &Need) {
        self.person(
            &self.for_admin(need),
            "Waiting for an admin. You can stop this with Ctrl+C and run it again.",
        );
    }

    fn person(&self, need: &Need, waiting: &str) {
        self.finish();
        let mut out = io::stderr();
        if self.json {
            let asked = Asked { person: need.clone() };
            drop(writeln!(out, "{}", serde_json::to_string(&asked).unwrap_or_default()));
        } else {
            drop(words::need(&mut out, need, words::window(&io::stderr())));
            drop(writeln!(out, "\n{waiting}\n"));
        }
    }
}

impl Guide for Teller {
    fn needs(&self, need: &Need) {
        self.person(
            &self.with_code(need),
            "Waiting for you. You can stop this with Ctrl+C and continue later with wordperch setup.",
        );
    }

    fn tailscale(&self) -> Option<Tailscale> {
        if !self.asks {
            return None;
        }
        self.finish();
        let mut out = io::stderr();
        loop {
            drop(write!(out, "{}", words::WHO).and_then(|()| out.flush()));
            let mut typed = String::new();
            if io::stdin().lock().read_line(&mut typed).unwrap_or(0) == 0 {
                return None;
            }
            if let Some(who) = who(typed.trim()) {
                return Some(who);
            }
        }
    }

    fn books(&self, found: &Shelves) -> Option<Books> {
        if !self.asks {
            return None;
        }
        self.finish();
        let mut out = io::stderr();
        drop(words::shelves(&mut out, found));
        drop(write!(
            out,
            "\nType a number or the path of another folder. Press Enter to choose your books in the app: "
        ));
        drop(out.flush());
        let mut typed = String::new();
        drop(io::stdin().lock().read_line(&mut typed));
        let home = std::env::var_os("HOME").map(PathBuf::from);
        chosen(typed.trim(), found, home.as_deref())
    }
}

fn who(typed: &str) -> Option<Tailscale> {
    match typed {
        "" | "1" => Some(Tailscale::MyDevices),
        "2" => Some(Tailscale::Family),
        "3" => Some(Tailscale::Off),
        _ => None,
    }
}

fn chosen(typed: &str, found: &Shelves, home: Option<&Path>) -> Option<Books> {
    if typed.is_empty() {
        return None;
    }
    let numbered = typed
        .parse::<usize>()
        .ok()
        .and_then(|number| found.folders.get(number.checked_sub(1)?));
    let folder = match numbered {
        Some(found) => PathBuf::from(&found.folder),
        None => at_home(Path::new(typed), home),
    };
    Some(Books::Folder(folder))
}

pub(crate) fn at_home(path: &Path, home: Option<&Path>) -> PathBuf {
    match (path.strip_prefix("~"), home) {
        (Ok(rest), Some(home)) => home.join(rest),
        _ => path.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use wordperch_manager_api::{BooksFound, Kind, Step};

    use super::*;

    #[test]
    fn the_bar_fills_as_the_work_goes_on() {
        let start = bar(&Progress::of(Kind::Setup, Step::Unpack));
        let end = bar(&Progress::of(Kind::Setup, Step::Done));
        assert_eq!(start, "[###-----------------]  15%  Unpacking it");
        assert_eq!(end, "[####################] 100%  Done");
        for step in Step::UPDATE.windows(2) {
            let share = |step| Progress::of(Kind::Update, step).percent;
            assert!(share(step[0]) < share(step[1]), "{step:?}");
        }
    }

    #[test]
    fn only_a_clear_answer_opens_the_server_to_the_internet() {
        assert_eq!(who(""), Some(Tailscale::MyDevices));
        assert_eq!(who("2"), Some(Tailscale::Family));
        assert_eq!(who("3"), Some(Tailscale::Off));
        for unclear in ["family", "y", "22", "1 2"] {
            assert_eq!(who(unclear), None, "{unclear}");
        }
        assert!(words::WHO.contains("anyone on the internet") && words::WHO.contains("Let's Encrypt"));
    }

    #[test]
    fn an_answer_is_a_number_from_the_list_or_a_folder() {
        let found = Shelves {
            folders: vec![BooksFound {
                folder: "/home/ada/Novels".to_owned(),
                books: 3,
            }],
            kavita: None,
        };
        let answer = |typed| chosen(typed, &found, Some(Path::new("/home/ada")));
        let folder = |path: &str| Some(Books::Folder(path.into()));
        assert_eq!(answer("1"), folder("/home/ada/Novels"));
        assert_eq!(answer("~/Comics"), folder("/home/ada/Comics"));
        assert_eq!(answer("/srv/books"), folder("/srv/books"));
        assert_eq!(answer("7"), folder("7"));
        assert_eq!(answer(""), None);
    }
}
