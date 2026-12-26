use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use rustix::fs::{FlockOperation, flock};
use serde::{Deserialize, Serialize};
use wordperch_manager_api::{Code, Problem, Release, Service};
use wordperch_store::DATABASE_FILE;

use crate::files::{own_folder, remove_file, write_whole};
use crate::{Expected, Host, Installer, failed};

pub const OLD_SERVICE: &str = "wordperch-stable.service";
pub const OLD_TIMER: &str = "wordperch-backup.timer";
pub const BLOCK: &str = "wordperch-taken-over.conf";
const PORT_SETTING: &str = "WORDPERCH_PORT=";
const AT_WORK: &str = ".maintenance";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Old {
    pub(crate) folder: PathBuf,
    pub(crate) port: u16,
    pub(crate) release: Release,
    pub(crate) reached: bool,
    pub(crate) timer: bool,
}

pub(crate) fn refused(why: impl Into<String>) -> Problem {
    Problem::new(Code::OldServerRefused, why)
}

fn is_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|found| found.is_file())
}

impl Old {
    pub(crate) fn data(&self) -> PathBuf {
        self.folder.join("data")
    }

    pub(crate) fn state(&self) -> PathBuf {
        self.data().join("state")
    }

    pub(crate) fn database_file(&self) -> PathBuf {
        self.state().join(DATABASE_FILE)
    }

    pub(crate) fn start(&self) -> PathBuf {
        self.folder.join("start")
    }

    pub(crate) fn expected(&self, base: String) -> Expected {
        Expected {
            base,
            version: self.release.version.clone(),
            build: self.release.build,
            page: None,
        }
    }

    pub(crate) fn here(&self) -> Expected {
        self.expected(format!("http://127.0.0.1:{}", self.port))
    }

    pub(crate) fn database(&self) -> Result<Option<u64>, Problem> {
        let version = wordperch_store::replace::applied(&self.state())
            .map_err(|error| refused(format!("The old server's database can't be read: {error}.")))?;
        crate::steps::numbered(version)
    }

    pub(crate) fn quiet(&self) -> Result<Option<File>, Problem> {
        let file = match File::open(self.folder.join(AT_WORK)) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(failed("look at the old server's updates", &error)),
        };
        match flock(&file, FlockOperation::NonBlockingLockExclusive) {
            Ok(()) => Ok(Some(file)),
            Err(rustix::io::Errno::WOULDBLOCK) => Err(Problem::new(
                Code::Busy,
                "The old server is being updated or backed up. Try again when that is done.",
            )),
            Err(error) => Err(failed("look at the old server's updates", &error.into())),
        }
    }
}

fn runs_from(unit: &str, start: &Path) -> bool {
    unit.lines()
        .filter_map(|line| line.trim().strip_prefix("ExecStart="))
        .any(|program| match program.strip_prefix("%h/") {
            Some(below) => start.ends_with(below),
            None => Path::new(program) == start,
        })
}

fn port_in(start: &str) -> Option<u16> {
    let (_, rest) = start.split_once(PORT_SETTING)?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

impl<H: Host> Installer<H> {
    pub(crate) fn find_old(&self, folder: &Path) -> Result<Old, Problem> {
        let shown = folder.display();
        let folder = fs::canonicalize(folder).map_err(|error| refused(format!("{shown} can't be opened: {error}.")))?;
        let root = self.place.root();
        if !own_folder(&folder) || root.starts_with(&folder) || folder.starts_with(root) {
            return Err(refused(format!(
                "{shown} isn't a folder of yours apart from the new one."
            )));
        }
        for name in ["start", "server.env", "data/key.tink", "data/state/wordperch.sqlite3"] {
            if !is_file(&folder.join(name)) {
                return Err(refused(format!(
                    "{shown} has no {name}, so it isn't a household server."
                )));
            }
        }
        let unit = fs::read_to_string(self.outside.units.join(OLD_SERVICE)).unwrap_or_default();
        if !runs_from(&unit, &folder.join("start")) {
            return Err(refused(format!("{OLD_SERVICE} doesn't run from {shown}.")));
        }
        let start = fs::read_to_string(folder.join("start")).map_err(|error| failed("read how it starts", &error))?;
        let port = port_in(&start).ok_or_else(|| refused("Its start file doesn't say which port it uses."))?;
        let build: u32 = fs::read_link(folder.join("current"))
            .ok()
            .and_then(|target| target.file_name()?.to_str()?.parse().ok())
            .ok_or_else(|| refused("Its current link doesn't name a build."))?;
        if self.host.state(OLD_SERVICE) != Service::Running {
            return Err(Problem::new(Code::OldServerNotReady, "The old server isn't running."));
        }
        let (version, serves) = self
            .host
            .served(&format!("http://127.0.0.1:{port}"))
            .ok_or_else(|| Problem::new(Code::OldServerNotReady, "The old server doesn't answer."))?;
        if serves != i64::from(build) {
            return Err(Problem::new(
                Code::OldServerNotReady,
                format!("Build {serves} answers, but build {build} is selected."),
            ));
        }
        let old = Old {
            release: Release {
                name: format!("household-{build}"),
                version,
                build,
                commit: String::new(),
                local_build: true,
            },
            folder,
            port,
            reached: false,
            timer: false,
        };
        self.host
            .ready(&old.here())
            .map_err(|why| Problem::new(Code::OldServerNotReady, format!("The old server isn't ready: {why}.")))?;
        Ok(old)
    }

    fn block_file(&self) -> PathBuf {
        self.outside.units.join(format!("{OLD_SERVICE}.d")).join(BLOCK)
    }

    pub(crate) fn is_blocked(&self) -> bool {
        self.block_file().exists()
    }

    pub(crate) fn block_old(&self) -> Result<(), Problem> {
        let file = self.block_file();
        let text = format!(
            "# Made by WordPerch for {}\n[Unit]\nAssertPathExists=!{}\n",
            self.place.shown(),
            self.place.record().display().to_string().replace('%', "%%")
        );
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder).map_err(|error| failed("keep the old server from starting", &error))?;
        }
        write_whole(&file, text.as_bytes(), 0o644)
            .map_err(|error| failed("keep the old server from starting", &error))?;
        self.host.reload()?;
        self.host.disable(OLD_SERVICE)
    }

    pub(crate) fn unblock_old(&self) -> Result<(), Problem> {
        let file = self.block_file();
        remove_file(&file).map_err(|error| failed("let the old server start", &error))?;
        if let Some(folder) = file.parent() {
            drop(fs::remove_dir(folder));
        }
        self.host.reload()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_service_has_to_run_from_the_folder_named() {
        let start = Path::new("/home/ada/wordperch-stable/start");
        assert!(runs_from("[Service]\nExecStart=%h/wordperch-stable/start\n", start));
        assert!(runs_from("ExecStart=/home/ada/wordperch-stable/start", start));
        assert!(!runs_from("ExecStart=%h/wordperch-preview/start", start));
        assert!(!runs_from("ExecStart=/home/bo/wordperch-stable/start", start));
        assert!(!runs_from("", start));
    }

    #[test]
    fn the_port_comes_from_the_start_file() {
        assert_eq!(
            port_in("export A=1 WORDPERCH_PORT=18790 WORDPERCH_LOCAL_PORT=18790"),
            Some(18790)
        );
        assert_eq!(port_in("exec server"), None);
    }
}
