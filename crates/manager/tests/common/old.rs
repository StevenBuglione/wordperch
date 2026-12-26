use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use wordperch_manager::{BLOCK, Expected, Host as _, OLD_SERVICE, OLD_TIMER};
use wordperch_manager_api::{Bundle, Change, Manager as _, Problem, Service, Step, Takeover};
use wordperch_store::DATABASE_FILE;

use super::{Build, Computer, Home, OLDER, SEED, unsigned};

pub(crate) const BUILD: u32 = 1;
pub(crate) const BASE: &str = "http://127.0.0.1:18790";
pub(crate) const LAST_PLACE: i64 = 77;
pub(crate) const ADDRESS: &str = "https://books.example.com";

pub(crate) fn database(home: &Path) -> PathBuf {
    home.join("stable/data/state").join(DATABASE_FILE)
}

pub(crate) fn read_on(home: &Path, offset: i64) {
    Connection::open(database(home))
        .unwrap()
        .execute(
            "UPDATE reading_checkpoint SET utf16_offset=?, revision=revision+1",
            [offset],
        )
        .unwrap();
}

impl Computer {
    fn block(&self) -> PathBuf {
        self.home.join("units").join(format!("{OLD_SERVICE}.d")).join(BLOCK)
    }

    pub(super) fn start_old(&self) {
        let blocked = self.block().exists() && self.home.join("wordperch/installation.json").exists();
        if blocked || self.inner().old_breaks {
            self.set(OLD_SERVICE, if blocked { Service::Stopped } else { Service::Failed });
            return;
        }
        assert_ne!(
            self.state(wordperch_manager::SERVICE),
            Service::Running,
            "two servers at once"
        );
        let whole: String = Connection::open(database(&self.home))
            .unwrap()
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .unwrap();
        assert_eq!(whole, "ok");
        self.set(OLD_SERVICE, Service::Running);
    }

    pub(super) fn old_is_ready(&self, expected: &Expected) -> Result<(), String> {
        assert_eq!((expected.build, expected.base.as_str()), (BUILD, BASE));
        if self.state(OLD_SERVICE) == Service::Running {
            Ok(())
        } else {
            Err("it doesn't answer".to_owned())
        }
    }
}

impl Home {
    pub(crate) fn stable(&self) -> PathBuf {
        self.path("stable")
    }

    pub(crate) fn with_an_old_server() -> Self {
        let home = Self::new();
        let folder = home.stable();
        for name in [
            "data/state",
            "data/assets/originals",
            "data/plugins",
            "data/state/agents",
            "releases/1",
            "agents",
        ] {
            fs::create_dir_all(folder.join(name)).unwrap();
        }
        let start = "export WORDPERCH_BIND_ADDRESS=127.0.0.1 WORDPERCH_PORT=18790 WORDPERCH_LOCAL_PORT=18790\n";
        for (name, text) in [
            ("start", start),
            (
                "server.env",
                "export WORDPERCH_PUBLIC_ORIGIN=https://books.example.com WORDPERCH_NIGHTLY_BACKUPS=off\n",
            ),
            (
                "agents/1.env",
                "export WORDPERCH_CLAUDE_PROGRAM=\"$PWD/agents/claude\"\n",
            ),
            ("agents/claude", "claude"),
            ("data/key.tink", "key"),
            ("data/plugins/clock.wasm", "clock"),
            ("data/assets/originals/lantern.epub", "a book"),
            (".maintenance", ""),
        ] {
            fs::write(folder.join(name), text).unwrap();
        }
        std::os::unix::fs::symlink("releases/1", folder.join("current")).unwrap();
        fs::write(database(&home.path("")), &*OLDER).unwrap();
        Connection::open(database(&home.path("")))
            .unwrap()
            .execute_batch(SEED)
            .unwrap();
        fs::create_dir_all(home.path("units")).unwrap();
        let unit = format!("[Service]\nExecStart={}\n", folder.join("start").display());
        fs::write(home.path("units").join(OLD_SERVICE), unit).unwrap();
        fs::write(home.path("units").join(OLD_TIMER), "[Timer]\n").unwrap();
        for unit in [OLD_SERVICE, OLD_TIMER] {
            home.computer.enable(unit).unwrap();
            home.computer.start(unit).unwrap();
        }
        home
    }

    pub(crate) fn takeover(&self, to: &Build, dry_run: bool) -> Result<Change, Problem> {
        let request = Takeover {
            bundle: Bundle {
                dry_run,
                ..unsigned(&self.bundle(to))
            },
            folder: self.stable(),
        };
        self.manager().take_over(&request, &())
    }

    pub(crate) fn old_db(&self) -> Connection {
        Connection::open(database(&self.path(""))).unwrap()
    }

    pub(crate) fn old_place(&self) -> i64 {
        self.old_db()
            .query_row("SELECT utf16_offset FROM reading_checkpoint", [], |row| row.get(0))
            .unwrap()
    }

    pub(crate) fn old_runs(&self) -> bool {
        self.computer.state(OLD_SERVICE) == Service::Running
    }

    pub(crate) fn old_starts_alone(&self) -> (bool, bool) {
        let enabled = |unit| self.computer.is_enabled(unit);
        (enabled(OLD_SERVICE), enabled(OLD_TIMER))
    }

    pub(crate) fn old_breaks(&self) {
        self.computer.inner().old_breaks = true;
    }

    pub(crate) fn someone_reads_at(&self, step: Step, point: &str) {
        self.computer.inner().reads_at = Some((step, point.to_owned()));
    }

    pub(crate) fn programs_dont_start(&self, why: &'static str) {
        self.computer.inner().wont_run = Some(why);
    }
}
