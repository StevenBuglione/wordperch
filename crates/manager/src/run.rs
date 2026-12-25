use std::fs;
use std::time::{Duration, Instant};

use wordperch_manager_api::{Bundle as Asked, Code, Kind, Problem, Release, Step};

use crate::bundle::{Bundle, sha256};
use crate::files::{copy_folder, copy_synced, private_folder};
use crate::install::note;
use crate::operation::Operation;
use crate::record::{Installation, Previous};
use crate::settings::Folders;
use crate::{Host, Installer, Lock, SERVICE, failed, remove, steps};

const HANDOVER: Duration = Duration::from_secs(20);
const LOOK_AGAIN: Duration = Duration::from_millis(100);
const REHEARSAL_LIMIT: Duration = Duration::from_mins(15);
const BACKUPS: usize = 2;
const TRIES: u32 = 5;

impl<H: Host> Installer<H> {
    pub fn resume(&self) -> Result<(), Problem> {
        let since = Instant::now();
        let _lock = loop {
            let lock = Lock::alone(&self.place.lock()).map_err(|error| failed("lock the installation", &error))?;
            match lock {
                Some(lock) => break lock,
                None if since.elapsed() > HANDOVER => return Err(self.busy()),
                None => self.host.pause(LOOK_AGAIN),
            }
        };
        let Some(mut operation) = self.unfinished()? else {
            return Ok(());
        };
        let mut record = self.installed()?;
        let outcome = match operation.kind {
            Kind::Update => self.run_update(&mut operation, &mut record),
            Kind::Rollback => self.run_rollback(&mut operation, &mut record),
            Kind::Install | Kind::Setup => Err(Problem::new(
                Code::RecordUnreadable,
                "An install is never left for later.",
            )),
        };
        outcome.or_else(|problem| self.give_up(&mut operation, problem))
    }

    fn give_up(&self, operation: &mut Operation, problem: Problem) -> Result<(), Problem> {
        operation.failures += 1;
        if operation.failures < TRIES {
            self.note_down(operation)?;
            return Err(problem);
        }
        let started = self.host.start(SERVICE).is_ok();
        let message = operation
            .problem
            .as_ref()
            .map_or_else(String::new, |first| format!("{} ", first.message));
        let mut last = Problem::new(Code::ServerDown, format!("{message}{}", problem.message));
        if started {
            last = last.because(
                "WordPerch stopped trying to finish the change and started the server as it is. Your data and its backups are complete.",
            );
        }
        self.finish(operation, Some(last))
    }

    fn run_update(&self, operation: &mut Operation, record: &mut Installation) -> Result<(), Problem> {
        match operation.step {
            Step::Undo => {
                let problem = operation.problem.clone().unwrap_or_else(interrupted);
                return self.undo(operation, record, problem);
            }
            Step::GoBack => {
                let problem = operation.problem.clone().unwrap_or_else(interrupted);
                return self.go_back(operation, record, problem);
            }
            step if operation.begun && step < Step::Switch => return self.undo(operation, record, interrupted()),
            Step::Check
            | Step::Unpack
            | Step::Rehearse
            | Step::Stop
            | Step::Backup
            | Step::Switch
            | Step::Start
            | Step::Ready
            | Step::Keep
            | Step::Address
            | Step::Books
            | Step::Person
            | Step::Done => {}
        }
        if operation.step < Step::Switch
            && let Err(problem) = self.prepare(operation, record)
        {
            let step = operation.step;
            return self.undo(operation, record, problem.at(step));
        }
        if operation.step < Step::Keep
            && let Err(why) = self.move_forward(operation, record)
        {
            let to = operation.to.words();
            let problem = Problem::new(Code::UpdateWentBack, format!("{to} didn't become ready: {why}."));
            let step = operation.step;
            return self.go_back(operation, record, problem.at(step));
        }
        self.keep_update(operation, record)
    }

    fn prepare(&self, operation: &mut Operation, record: &mut Installation) -> Result<(), Problem> {
        self.enter(operation, Step::Check)?;
        let mut bundle = self.same_bundle(operation, record)?;
        bundle.check_contents()?;
        self.check_space(self.room_for(&bundle))?;

        self.enter(operation, Step::Unpack)?;
        record.add(&operation.to);
        self.save(record)?;
        self.unpack(&mut bundle, &operation.to.name)?;
        self.host.passed(Step::Unpack, "done");

        self.enter(operation, Step::Rehearse)?;
        self.rehearse(operation, record)?;
        self.host.passed(Step::Rehearse, "done");

        self.enter(operation, Step::Stop)?;
        self.host.stop(SERVICE)?;
        self.host.passed(Step::Stop, "done");

        self.enter(operation, Step::Backup)?;
        self.back_up(operation, record)?;
        self.host.passed(Step::Backup, "done");
        Ok(())
    }

    fn same_bundle(&self, operation: &Operation, record: &Installation) -> Result<Bundle, Problem> {
        let asked = Asked {
            file: operation.bundle.clone().unwrap_or_default(),
            trust: steps::trust(operation.unsigned),
            dry_run: false,
        };
        let bundle = self.open_bundle(&asked, record.own_key.as_deref())?;
        if operation.manifest_sha256.as_deref() == Some(sha256(&bundle.manifest_text).as_str()) {
            Ok(bundle)
        } else {
            Err(crate::bundle::damaged("another file took its place"))
        }
    }

    fn rehearse(&self, operation: &Operation, record: &Installation) -> Result<(), Problem> {
        let failing = |why: &str| {
            Problem::new(
                Code::RehearsalFailed,
                format!("{} didn't work on a copy of your data: {why}", operation.to.words()),
            )
        };
        let work = self.clean_work()?;
        let [copy, state, assets, plugins] = ["copy", "state", "assets", "plugins"].map(|name| work.join(name));
        for folder in [&state, &assets, &plugins, &assets.join("originals")] {
            private_folder(folder).map_err(|error| failed("make a copy to try", &error))?;
        }
        let key = work.join("key.tink");
        let held = self.database()?.is_some();
        if held {
            let args = ["backup".into(), "create".into(), copy.clone().into()];
            let run = self.server(record, &operation.from, &args)?;
            self.host.server(&run).map_err(|why| {
                Problem::new(Code::UpdateBackupFailed, format!("Your data couldn't be copied: {why}"))
            })?;
            copy_synced(
                &copy.join(wordperch_store::DATABASE_FILE),
                &state.join(wordperch_store::DATABASE_FILE),
                0o600,
            )
            .map_err(|error| failed("make a copy to try", &error))?;
        }
        copy_synced(&self.place.key(), &key, 0o600)
            .and_then(|()| copy_folder(&self.place.plugins(), &plugins))
            .map_err(|error| failed("make a copy to try", &error))?;
        let folders = Folders {
            state: &state,
            assets: &assets,
            plugins: &plugins,
            key: &key,
        };
        let port = self
            .host
            .free_port()
            .map_err(|error| failed("find a free port", &error))?;
        let serving = self.rehearsal(record, &operation.to, port, folders, &[])?;
        let expected = self.expected(&operation.to, format!("http://127.0.0.1:{port}"))?;
        self.host
            .trial(&serving, &expected, REHEARSAL_LIMIT)
            .map_err(|why| failing(&why))?;
        if held {
            let lost = work.join("lost.json");
            let before = Folders {
                state: &copy,
                ..folders
            };
            let upgraded = state.join(wordperch_store::DATABASE_FILE);
            let args = [
                "backup".into(),
                "export-since".into(),
                upgraded.into(),
                lost.clone().into(),
            ];
            let run = self.rehearsal(record, &operation.to, port, before, &args)?;
            self.host.server(&run).map_err(|why| failing(&why))?;
            let missing = crate::back::count(&lost).ok_or_else(|| failing("its answer can't be read"))?;
            if missing > 0 {
                return Err(failing(&format!(
                    "it would lose or change {missing} things readers wrote"
                )));
            }
        }
        self.clean_work().map(drop)
    }

    pub(crate) fn clean_work(&self) -> Result<std::path::PathBuf, Problem> {
        let work = self.place.work();
        remove::tree(self.place.root(), &work)?;
        private_folder(&work).map_err(|error| failed("make a folder to work in", &error))?;
        Ok(work)
    }

    fn back_up(&self, operation: &mut Operation, record: &Installation) -> Result<(), Problem> {
        if self.database()?.is_none() {
            return Ok(());
        }
        let failing = |why: String| {
            Problem::new(
                Code::UpdateBackupFailed,
                format!("Your data couldn't be backed up: {why}."),
            )
        };
        let backups = self.place.backups();
        let folder = backups.join(&operation.id);
        remove::tree(self.place.root(), &folder)?;
        for made in [&backups, &folder] {
            private_folder(made).map_err(|error| failing(error.to_string()))?;
        }
        let data = folder.join("data");
        let args = ["backup".into(), "before-update".into(), data.clone().into()];
        let run = self.server(record, &operation.from, &args)?;
        self.host.server(&run).map_err(failing)?;
        copy_synced(&self.place.key(), &folder.join("key.tink"), 0o600)
            .and_then(|()| copy_folder(&self.place.plugins(), &folder.join("plugins")))
            .map_err(|error| failing(error.to_string()))?;
        wordperch_store::snapshot::verify(&data).map_err(|error| failing(error.to_string()))?;
        fs::File::open(&folder)
            .and_then(|folder| Ok(rustix::fs::syncfs(folder)?))
            .map_err(|error| failing(error.to_string()))?;
        operation.backup = Some(operation.id.clone());
        self.note_down(operation)
    }

    fn move_forward(&self, operation: &mut Operation, record: &Installation) -> Result<(), String> {
        let said = |problem: Problem| problem.message;
        if operation.step < Step::Start {
            self.enter(operation, Step::Switch).map_err(said)?;
            self.point_to(&operation.to).map_err(said)?;
            self.host.passed(Step::Switch, "done");
        }
        if operation.step < Step::Ready {
            self.enter(operation, Step::Start).map_err(said)?;
            self.host.stop(SERVICE).map_err(said)?;
            self.host.start(SERVICE).map_err(said)?;
            self.host.passed(Step::Start, "done");
        }
        self.enter(operation, Step::Ready).map_err(said)?;
        self.bring_up(record, &operation.to)?;
        self.host.passed(Step::Ready, "done");
        Ok(())
    }

    fn keep_update(&self, operation: &mut Operation, record: &mut Installation) -> Result<(), Problem> {
        self.enter(operation, Step::Keep)?;
        record.previous = Some(Previous {
            release: operation.from.clone(),
            backup: operation.backup.clone(),
            since: crate::now(),
        });
        record.went_back_from = None;
        record.failed.retain(|name| *name != operation.to.name);
        self.save(record)?;
        self.host.passed(Step::Keep, "saved");
        if !self.adopt_manager(record, &operation.to)? {
            operation.notes.push(note(
                "The new version's manager can't read this installation, so the one before stays.",
                None,
                false,
            ));
        }
        self.host.passed(Step::Keep, "manager");
        self.settle_running(operation, record)
    }

    pub(crate) fn settle_running(&self, operation: &mut Operation, record: &mut Installation) -> Result<(), Problem> {
        let up = if operation.was_running {
            self.bring_up(record, &operation.to)
        } else {
            Ok(())
        };
        self.settle(operation, record, up.err().map(|why| crate::install::not_ready(&why)))
    }

    pub(crate) fn settle(
        &self,
        operation: &mut Operation,
        record: &mut Installation,
        problem: Option<Problem>,
    ) -> Result<(), Problem> {
        self.clear_out(operation, record)?;
        if !operation.was_running {
            self.host.stop(SERVICE)?;
        }
        self.host.passed(operation.step, "settled");
        self.finish(operation, problem)
    }

    fn clear_out(&self, operation: &mut Operation, record: &mut Installation) -> Result<(), Problem> {
        let current = self.current(record)?;
        let wanted = |release: &Release| {
            release.name == current.name
                || record
                    .previous
                    .as_ref()
                    .is_some_and(|previous| previous.release.name == release.name)
        };
        let (kept, old): (Vec<_>, Vec<_>) = record.releases.clone().into_iter().partition(wanted);
        let mut left = Vec::new();
        for release in old {
            if let Err(problem) = self.remove_release(&release) {
                operation.notes.push(note(
                    format!("{} was left in place. {}", release.words(), problem.message),
                    None,
                    true,
                ));
                left.push(release);
            }
        }
        record.releases = kept.into_iter().chain(left).collect();
        self.save(record)?;
        remove::tree(self.place.root(), &self.place.releases().join(crate::layout::UNPACKING))?;
        remove::tree(self.place.root(), &self.place.work())?;
        self.clear_backups(record)
    }

    fn clear_backups(&self, record: &Installation) -> Result<(), Problem> {
        let folder = self.place.backups();
        let looking = |error: std::io::Error| failed("look at its backups", &error);
        let mut names = Vec::new();
        for entry in fs::read_dir(&folder).map_err(looking)? {
            names.push(entry.map_err(looking)?.file_name().to_string_lossy().into_owned());
        }
        let needed = record.previous.as_ref().and_then(|previous| previous.backup.as_deref());
        names.sort_by_key(|name| std::cmp::Reverse((Some(name.as_str()) == needed, name.clone())));
        for name in names.iter().skip(BACKUPS) {
            if is_backup(name) {
                remove::tree(self.place.root(), &folder.join(name))?;
            }
        }
        Ok(())
    }

    fn undo(&self, operation: &mut Operation, record: &mut Installation, problem: Problem) -> Result<(), Problem> {
        operation.problem = Some(problem.clone());
        self.enter(operation, Step::Undo)?;
        if problem.code == Code::RehearsalFailed {
            record.set_aside(&operation.to);
        }
        self.point_to(&operation.from)?;
        if let Some(folder) = operation.backup.take().or_else(|| Some(operation.id.clone())) {
            remove::tree(self.place.root(), &self.place.backups().join(folder))?;
        }
        self.host.passed(Step::Undo, "cleared");
        let up = if operation.was_running {
            self.bring_up(record, &operation.from)
        } else {
            Ok(())
        };
        let problem = match up {
            Ok(()) => problem,
            Err(why) => down(&operation.from, &why, &problem),
        };
        self.settle(operation, record, Some(problem))
    }
}

pub(crate) fn down(release: &Release, why: &str, first: &Problem) -> Problem {
    let mut problem = Problem::new(
        Code::ServerDown,
        format!("{} {} isn't ready either: {why}.", first.message, release.words()),
    );
    problem.details.clone_from(&first.details);
    problem
}

fn interrupted() -> Problem {
    Problem::new(
        Code::Interrupted,
        "The update was interrupted before it switched versions, so it was undone.",
    )
}

fn is_backup(name: &str) -> bool {
    name.split_once('-').is_some_and(|(time, random)| {
        !time.is_empty()
            && time.bytes().all(|b| b.is_ascii_digit())
            && random.len() == 8
            && random.bytes().all(|b| b.is_ascii_hexdigit())
    })
}
