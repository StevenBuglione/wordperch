use std::ffi::OsString;

use wordperch_manager_api::{Change, Code, Outcome, Problem, Service, Start, Status};

use crate::install::{not_ready, note};
use crate::{Host, Installer, Lock, Run, SERVICE, UPDATER, failed};

const LOCKLESS: &str = "relay";

impl<H: Host> Installer<H> {
    pub(crate) fn look(&self) -> Result<Status, Problem> {
        let mut status = Status {
            installed: false,
            folder: self.place.shown(),
            address: None,
            release: None,
            service: Service::Missing,
            ready: false,
            starts_with_computer: false,
            previous: None,
            went_back_from: None,
            took_over: None,
            operation: None,
            notes: Vec::new(),
        };
        let Some(record) = self.record()?.filter(|record| record.complete) else {
            return Ok(status);
        };
        let release = self.current(&record)?;
        status.installed = true;
        status.address = Some(self.address(&record)?);
        status.service = self.host.state(SERVICE);
        status.starts_with_computer = self.host.starts_with_computer();
        status.operation = self.operation()?.map(|operation| operation.shown());
        if status.service == Service::Running {
            let expected = self.expected(&release, self.local_address(&record)?)?;
            match self.host.ready(&expected) {
                Ok(()) => {
                    status.ready = true;
                    status
                        .notes
                        .extend(self.kept_origin(&record).and_then(|_| self.address_note()));
                }
                Err(why) => status.notes.push(note(
                    format!("The server is running but isn't ready: {why}."),
                    Some("wordperch doctor"),
                    false,
                )),
            }
        }
        if release.local_build {
            status
                .notes
                .push(note("This is a local build. Nobody signed it.", None, false));
        }
        if !status.starts_with_computer {
            status.notes.push(note(
                "WordPerch starts when you sign in, not with the computer.",
                Some("sudo loginctl enable-linger \"$USER\""),
                true,
            ));
        }
        status.previous = record.previous.map(|previous| previous.release);
        status.went_back_from = record.went_back_from;
        status.took_over = record.took_over.map(|took| took.old.folder.display().to_string());
        status.release = Some(release);
        Ok(status)
    }

    pub(crate) fn start_server(&self, Start { port, dry_run }: Start) -> Result<Change, Problem> {
        self.installed()?;
        self.host.check_services()?;
        let lock = if dry_run { None } else { Some(self.alone(&())?) };
        let mut record = self.installed()?;
        let release = self.current(&record)?;
        let moves = port.filter(|port| *port != record.port);
        if let Some(port) = moves.filter(|port| !self.host.is_port_free(*port)) {
            return Err(self.port_taken(port));
        }
        let running = moves.is_none() && self.host.state(SERVICE) == Service::Running;
        let mut change = self.change(
            match (running, dry_run) {
                (true, _) => Outcome::AlreadyRunning,
                (false, true) => Outcome::Planned,
                (false, false) => Outcome::Started,
            },
            Some(release.clone()),
        );
        if let Some(port) = moves {
            record.port = port;
            change.plan.extend(dry_run.then(|| format!("Answer on port {port}")));
        }
        change.address = Some(self.address(&record)?);
        if dry_run {
            if !running {
                change.plan.push(format!("Start {}", release.words()));
            }
            return Ok(change);
        }
        if moves.is_some() {
            self.host.stop(SERVICE)?;
            self.save(&record)?;
        }
        self.write_units()?;
        self.start_and_check(&record, &release).map_err(|why| not_ready(&why))?;
        self.revive_address();
        self.hear_requests();
        drop(lock);
        Ok(change)
    }

    pub(crate) fn stop_server(&self, dry_run: bool) -> Result<Change, Problem> {
        self.installed()?;
        self.host.check_services()?;
        let lock = if dry_run { None } else { Some(self.alone(&())?) };
        let record = self.installed()?;
        let release = self.current(&record)?;
        let stopped = !matches!(self.host.state(SERVICE), Service::Running | Service::Starting);
        let mut change = self.change(
            match (stopped, dry_run) {
                (true, _) => Outcome::AlreadyStopped,
                (false, true) => Outcome::Planned,
                (false, false) => Outcome::Stopped,
            },
            Some(release.clone()),
        );
        if dry_run {
            if !stopped {
                change.plan.push(format!("Stop {}", release.words()));
            }
            return Ok(change);
        }
        self.host.stop(SERVICE)?;
        drop(lock);
        change.notes.push(note(
            "It starts again with the computer.",
            Some("wordperch start"),
            false,
        ));
        Ok(change)
    }

    pub fn serving(&self) -> Result<Option<Run>, Problem> {
        if self.unfinished()?.is_some() {
            let free = Lock::alone(&self.place.lock()).map_err(|error| failed("look at the running change", &error))?;
            if let Some(lock) = free {
                drop(lock);
                self.host.start(UPDATER)?;
                return Ok(None);
            }
        }
        let record = self.installed()?;
        let release = self.current(&record)?;
        self.tell_all();
        self.server(&record, &release, &[]).map(Some)
    }

    pub fn server_command(&self, args: &[OsString]) -> Result<(Run, Option<Lock>), Problem> {
        let record = self.installed()?;
        let Some(word) = args.first() else {
            return Err(Problem::new(
                Code::BadArguments,
                "Name one of the server's own commands.",
            ));
        };
        let lock = if word == LOCKLESS {
            None
        } else {
            let lock = Lock::shared_with_successor(&self.place.lock())
                .map_err(|error| failed("look at the running change", &error))?;
            if lock.is_none() || self.unfinished()?.is_some() {
                return Err(self.busy());
            }
            lock
        };
        let release = self.current(&record)?;
        Ok((self.server(&record, &release, args)?, lock))
    }
}
