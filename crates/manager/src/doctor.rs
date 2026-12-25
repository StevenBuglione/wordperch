use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::{fs, io};

use wordperch_manager_api::{Check, Checkup, Code, Condition, Finding, Problem, Release, Service};

use crate::files::{copy_synced, own_folder, remove_file};
use crate::record::{Installation, unreadable};
use crate::steps::MARGIN;
use crate::{Host, Installer, Lock, MANAGER_PROGRAM, Reach, SERVICE, failed, units};

const PORTS_TRIED: u16 = 50;
const STOPPERS: [Check; 4] = [Check::Installation, Check::Settings, Check::Database, Check::Key];
const LONGEST_KEY: u64 = 64 * 1024;
const UNEXPLAINED: &str = "Nothing else in this list explains it. It may still be starting. The repair waits for that, then starts it again. If it doesn't help, journalctl --user -u wordperch.service -n 50 shows the last lines of its log.";
const WAITS: &str = "Not checked, because it needs a running server.";

impl<H: Host> Installer<H> {
    pub(crate) fn check_up(&self, fix: bool) -> Result<Checkup, Problem> {
        let first = self.look_over()?;
        if !fix {
            return Ok(Checkup::new(self.place.shown(), first));
        }
        let mut tried = Vec::new();
        for found in first {
            if let Some(code) = code(&found)
                && self.repair(code)
            {
                tried.push(found);
            }
        }
        let mut findings = self.look_over()?;
        let new_key = tried.iter().any(|found| found.check == Check::Key);
        if new_key || findings.iter().any(may_start) {
            self.start_again(new_key);
            findings = self.look_over()?;
        }
        for mut found in tried {
            if !findings.iter().any(|left| code(left) == code(&found)) {
                found.condition = Condition::Fixed;
                findings.retain(|left| left.check != found.check || left.condition != Condition::Good);
                findings.push(found);
            }
        }
        Ok(Checkup::new(self.place.shown(), findings))
    }

    fn repair(&self, code: Code) -> bool {
        if code == Code::NotWithComputer {
            return self.host.start_with_computer();
        }
        if [Code::ServerStopped, Code::ServerNotReady].contains(&code) {
            return true;
        }
        if code == Code::AddressMakerStopped {
            self.revive_address();
            return true;
        }
        let mended = if code == Code::ChangeUnfinished {
            self.alone(&()).map(drop)
        } else if code == Code::ServiceMissing {
            self.mend_service()
        } else if code == Code::KeyLost {
            self.find_key()
        } else if code == Code::KeyRefused {
            self.close_key()
        } else if [Code::BackupFailed, Code::BackupMissing].contains(&code) {
            self.ask(&["backup", "now"]).map(drop)
        } else {
            return false;
        };
        mended.is_ok()
    }

    fn start_again(&self, at_once: bool) {
        let started = self.alone(&()).and_then(|lock| {
            let record = self.installed()?;
            let release = self.current(&record)?;
            let is_up = matches!(self.host.state(SERVICE), Service::Running | Service::Starting);
            if at_once || !is_up || self.become_ready(&record, &release).is_err() {
                self.host.stop(SERVICE)?;
                drop(self.start_and_check(&record, &release));
            }
            drop(lock);
            Ok(())
        });
        drop(started);
    }

    fn mend_service(&self) -> Result<(), Problem> {
        let _lock = self.alone(&())?;
        self.write_units()?;
        self.host.enable(SERVICE)
    }

    fn close_key(&self) -> Result<(), Problem> {
        let _lock = self.alone(&())?;
        let key = self.place.key();
        let doing = |error: &io::Error| failed("make the key private", error);
        let found = fs::symlink_metadata(&key).map_err(|error| doing(&error))?;
        if !found.is_file() {
            return Err(doing(&io::Error::other("it isn't a plain file")));
        }
        fs::set_permissions(&key, fs::Permissions::from_mode(0o600)).map_err(|error| doing(&error))
    }

    fn kept_keys(&self) -> Vec<PathBuf> {
        let mut folders: Vec<PathBuf> = fs::read_dir(self.place.backups())
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|folder| own_folder(folder))
            .collect();
        folders.sort_by_key(|folder| fs::metadata(folder).and_then(|found| found.modified()).ok());
        let keys = folders.into_iter().rev().map(|folder| folder.join("key.tink"));
        keys.filter(|key| fs::symlink_metadata(key).is_ok_and(|found| found.is_file() && found.len() <= LONGEST_KEY))
            .collect()
    }

    fn find_key(&self) -> Result<(), Problem> {
        let key = self.place.key();
        let doing = |error: &io::Error| failed("put the key back", error);
        for kept in self.kept_keys() {
            let lock = self.alone(&())?;
            copy_synced(&kept, &key, 0o600).map_err(|error| doing(&error))?;
            drop(lock);
            let fits = self.server_findings().is_ok_and(|found| {
                found
                    .iter()
                    .any(|found| found.check == Check::Key && found.condition == Condition::Good)
            });
            if fits {
                return Ok(());
            }
            remove_file(&key).map_err(|error| doing(&error))?;
        }
        Err(doing(&io::Error::other("no backup holds it")))
    }

    fn look_over(&self) -> Result<Vec<Finding>, Problem> {
        let record = match self.installed() {
            Err(problem) if problem.code == Code::RecordUnreadable => {
                return Ok(vec![Finding::broken(Check::Installation, problem)]);
            }
            installed => installed?,
        };
        if let Some(found) = self.change_running()? {
            return Ok(vec![found]);
        }
        let release = match self.current(&record) {
            Ok(release) => release,
            Err(problem) => return Ok(vec![Finding::broken(Check::Installation, problem)]),
        };
        let mut found = vec![self.program(&release)];
        found.extend(self.little_space());
        let address = match self.address(&record) {
            Ok(address) => address,
            Err(problem) => {
                let service = self.service(&record, &release, Some(&problem));
                found.extend([Finding::broken(Check::Settings, problem), service]);
                return Ok(found);
            }
        };
        match self.server_findings() {
            Ok(findings) => found.extend(
                findings
                    .into_iter()
                    .filter(|theirs| theirs.check != Check::Disk || !found.iter().any(|ours| ours.check == Check::Disk))
                    .collect::<Vec<_>>(),
            ),
            Err(problem) => found.push(Finding {
                condition: Condition::Unknown,
                ..Finding::notice(Check::Database, problem)
            }),
        }
        let blocker = found
            .iter()
            .filter(|found| found.condition == Condition::Broken && STOPPERS.contains(&found.check))
            .find_map(|found| found.problem.as_ref());
        let service = self.service(&record, &release, blocker);
        let running = service.condition == Condition::Good;
        found.push(service);
        found.push(self.startup());
        found.push(match self.address_finding(&record, running)? {
            Some(finding) => finding,
            None => self.reached(&release, &address, running)?,
        });
        Ok(found)
    }

    fn change_running(&self) -> Result<Option<Finding>, Problem> {
        let lock = Lock::alone(&self.place.lock()).map_err(|error| failed("look at the running change", &error))?;
        if lock.is_none() {
            return Ok(Some(Finding {
                condition: Condition::Unknown,
                ..Finding::notice(Check::Installation, self.busy())
            }));
        }
        let left = self.unfinished()?;
        Ok(left.map(|left| {
            let message = format!("A change stopped halfway: {}.", left.step.words());
            Finding::broken(Check::Installation, Problem::new(Code::ChangeUnfinished, message))
        }))
    }

    fn program(&self, release: &Release) -> Finding {
        let wrong = self.wrong_files(release);
        if wrong.is_empty() {
            Finding::good(Check::Installation, format!("{} is complete.", release.words()))
        } else {
            Finding::broken(Check::Installation, damaged(release, wrong))
        }
    }

    fn wrong_files(&self, release: &Release) -> Vec<String> {
        let manifest = match self.manifest(release) {
            Ok(manifest) => manifest,
            Err(problem) => return vec![problem.message],
        };
        let folder = self.place.release(&release.name);
        let same = |path: &str, sha256: &str| {
            let read = fs::File::open(folder.join(path)).and_then(crate::bundle::digest);
            read.is_ok_and(|(found, _)| found == sha256)
        };
        let mut wrong: Vec<String> = manifest
            .files
            .iter()
            .filter(|file| !same(&file.path, &file.sha256))
            .map(|file| file.path.clone())
            .collect();
        if !same(MANAGER_PROGRAM, &manifest.manager.sha256) {
            wrong.push(MANAGER_PROGRAM.to_owned());
        }
        wrong
    }

    fn little_space(&self) -> Option<Finding> {
        let free = self.host.free_space(self.place.root()).ok()?;
        (free < MARGIN).then(|| {
            let message = format!("The server's disk has only {} MB left.", free / (1024 * 1024));
            Finding::broken(Check::Disk, Problem::new(Code::DiskFull, message))
        })
    }

    pub(crate) fn ask(&self, words: &[&str]) -> Result<String, Problem> {
        let words: Vec<_> = words.iter().map(Into::into).collect();
        let (run, _lock) = self.server_command(&words)?;
        self.host
            .server(&run)
            .map_err(|why| Problem::new(Code::ServerCheckFailed, format!("The server couldn't answer: {why}")))
    }

    fn server_findings(&self) -> Result<Vec<Finding>, Problem> {
        let said = self.ask(&["admin", "check"])?;
        serde_json::from_str(&said).map_err(|_| {
            Problem::new(
                Code::ServerCheckFailed,
                "The server's own check gave an answer this command can't read.",
            )
        })
    }

    pub(crate) fn recorded(&self, number: Option<i64>) -> Result<wordperch_manager_api::Logs, Problem> {
        let text = number.map(|number| number.to_string());
        let mut words = vec!["admin", "problems"];
        words.extend(text.as_deref());
        let said = self.ask(&words)?;
        let logs: wordperch_manager_api::Logs =
            serde_json::from_str(&said).map_err(|error| unreadable("the server's records", &error))?;
        match text {
            Some(text) if logs.entries.is_empty() => Err(Problem::new(
                Code::EntryMissing,
                format!("There is no recorded problem {text}."),
            )),
            _ => Ok(logs),
        }
    }

    fn service(&self, record: &Installation, release: &Release, blocker: Option<&Problem>) -> Finding {
        let broken = |problem| Finding::broken(Check::Service, problem);
        if !self.has_units() || !self.host.is_enabled(SERVICE) {
            let message = "The service that runs the server isn't as WordPerch made it.";
            return broken(Problem::new(Code::ServiceMissing, message));
        }
        let state = self.host.state(SERVICE);
        if matches!(state, Service::Running | Service::Starting) {
            let ready = self
                .local_address(record)
                .and_then(|base| self.expected(release, base))
                .map_err(|problem| problem.message)
                .and_then(|expected| self.host.ready(&expected));
            return match ready {
                Ok(()) => Finding::good(Check::Service, "The server is running."),
                Err(why) => broken(not_answering(
                    &format!("The server is running but isn't ready: {why}."),
                    blocker,
                )),
            };
        }
        if !self.host.is_port_free(record.port) {
            return broken(self.port_taken(record.port));
        }
        if state == Service::Failed {
            return broken(not_answering("The server stopped by itself several times.", blocker));
        }
        broken(Problem::new(Code::ServerStopped, "The server is stopped."))
    }

    pub(crate) fn port_taken(&self, port: u16) -> Problem {
        let free = (1..=PORTS_TRIED)
            .filter_map(|step| port.checked_add(step))
            .find(|port| self.host.is_port_free(*port));
        let problem = Problem::new(
            Code::PortInUse,
            format!("Another program is using port {port}, so the server can't start."),
        )
        .because("Stop that program, or move WordPerch to another port. A reverse proxy that leads to the old port needs the new one too.");
        match free {
            Some(free) => problem.fixed_by(format!("wordperch start --port {free}")),
            None => problem.fixed_by("wordperch start --port <another port>"),
        }
    }

    fn has_units(&self) -> bool {
        units::all(&self.place, &self.outside)
            .iter()
            .all(|(path, text)| fs::read(path).is_ok_and(|held| held == text.as_bytes()))
    }

    fn startup(&self) -> Finding {
        if self.host.starts_with_computer() {
            return Finding::good(Check::Startup, "The server starts with the computer.");
        }
        let message = "The server doesn't start with the computer.";
        Finding::notice(Check::Startup, Problem::new(Code::NotWithComputer, message))
    }

    fn reached(&self, release: &Release, address: &str, running: bool) -> Result<Finding, Problem> {
        let Some(base) = address
            .strip_suffix("/reader/")
            .filter(|address| address.starts_with("https://"))
        else {
            let message = "The server has no secure address, so phones can't connect.";
            return Ok(Finding::notice(
                Check::Address,
                Problem::new(Code::AddressNotSecure, message),
            ));
        };
        if !running {
            return Ok(Finding::unknown(Check::Address, WAITS));
        }
        let expected = self.expected(release, base.to_owned())?;
        let broken = |check, code, why: &str| Finding::broken(check, Problem::new(code, format!("{address} {why}.")));
        Ok(match self.host.reach(&expected) {
            Ok(()) => Finding::good(Check::Address, format!("{address} leads to this server.")),
            Err(Reach::Unknown) => broken(Check::Address, Code::AddressUnknown, "has a name nobody knows"),
            Err(Reach::Closed) => broken(Check::Address, Code::AddressClosed, "refuses connections"),
            Err(Reach::Elsewhere) => broken(Check::Address, Code::AddressElsewhere, "leads to something else"),
            Err(Reach::Certificate(why)) => broken(Check::Certificate, Code::CertificateRefused, why),
            Err(Reach::Untrusted) => Finding {
                condition: Condition::Notice,
                ..broken(
                    Check::Certificate,
                    Code::CertificateUntrusted,
                    "has a certificate from an issuer that isn't publicly trusted",
                )
            },
            Err(Reach::Silent) => Finding {
                condition: Condition::Notice,
                ..broken(Check::Address, Code::AddressSilent, "didn't answer from this computer")
            },
        })
    }
}

fn code(found: &Finding) -> Option<Code> {
    found.problem.as_ref().map(|problem| problem.code)
}

fn may_start(found: &Finding) -> bool {
    match code(found) {
        Some(Code::ServerStopped) => true,
        Some(Code::ServerNotReady) => found
            .problem
            .as_ref()
            .is_some_and(|problem| problem.cause == UNEXPLAINED),
        _ => false,
    }
}

fn damaged(release: &Release, files: Vec<String>) -> Problem {
    let message = format!("{} is damaged.", release.words());
    let mut problem = Problem::new(Code::ProgramDamaged, message);
    problem.details.files = files;
    problem
}

fn not_answering(message: &str, blocker: Option<&Problem>) -> Problem {
    let problem = Problem::new(Code::ServerNotReady, message);
    if let Some(blocker) = blocker {
        let mut problem = problem
            .because("Another problem in this list stops it. Fix that one first.")
            .fixed_by("wordperch start");
        problem.needs_person = blocker.needs_person;
        problem
    } else {
        problem.because(UNEXPLAINED).fixed_by("wordperch doctor --fix")
    }
}
