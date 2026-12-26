use std::fs;
use std::time::{Duration, Instant};

use wordperch_manager_api::{Code, Note, Problem, Service, Step};
use wordperch_store::DATABASE_FILE;
use wordperch_store::compare;

use super::mirror::{Pass, copy_program, mirror};
use super::old::Old;
use super::{TookOver, settings};
use crate::files::{remove_file, sync_folder, write_whole};
use crate::install::note;
use crate::operation::Operation;
use crate::record::Installation;
use crate::{Host, Installer, OLD_SERVICE, OLD_TIMER, SERVICE, failed, remove};

const OLD_LIMIT: Duration = Duration::from_secs(300);
const ADDRESS_LIMIT: Duration = Duration::from_secs(60);
const PAUSE: Duration = Duration::from_millis(250);

pub(super) fn undone(why: impl std::fmt::Display) -> Problem {
    Problem::new(Code::TakeoverUndone, format!("{why}"))
}

pub(crate) fn old_of(operation: &Operation) -> Result<Old, Problem> {
    operation
        .old
        .clone()
        .ok_or_else(|| crate::record::unreadable("the change it was making", &"it doesn't name the server from before"))
}

impl<H: Host> Installer<H> {
    pub(crate) fn run_takeover(&self, operation: &mut Operation) -> Result<(), Problem> {
        let mut record = self.record()?.ok_or_else(|| self.not_installed())?;
        let old = old_of(operation)?;
        let quiet = old.quiet();
        let busy = quiet.as_ref().err().cloned();
        let interrupted = || undone("The takeover was interrupted before it switched servers.");
        let step = operation.step;
        if step == Step::Undo {
            return self.leave_old(operation, &mut record, &old, undone_before(operation, interrupted()));
        }
        if step == Step::GoBack {
            let problem = undone_before(operation, interrupted());
            return self.fall_back(operation, &mut record, &old, problem);
        }
        if operation.begun && (step < Step::Switch || step == Step::Switch && !self.is_blocked()) {
            return self.leave_old(operation, &mut record, &old, interrupted());
        }
        if operation.step < Step::Switch {
            let ready = busy.map_or_else(|| self.copy_and_stop(operation, &record, &old), Err);
            if let Err(problem) = ready {
                let step = operation.step;
                return self.leave_old(operation, &mut record, &old, problem.at(step));
            }
        }
        if operation.step < Step::Keep
            && let Err(why) = self.take_its_place(operation, &mut record, &old)
        {
            let step = operation.step;
            return self.fall_back(operation, &mut record, &old, undone(why).at(step));
        }
        let kept = self.keep_takeover(operation, &mut record, &old);
        drop(quiet);
        kept
    }

    fn copy_and_stop(&self, operation: &mut Operation, record: &Installation, old: &Old) -> Result<(), Problem> {
        self.enter(operation, Step::Check)?;
        if self.host.state(OLD_SERVICE) != Service::Running {
            return Err(Problem::new(Code::OldServerNotReady, "The old server stopped."));
        }
        self.enter(operation, Step::Copy)?;
        let carried = settings::carried(old, &self.place)?;
        let copying = |error: std::io::Error| failed("copy the old server's data", &error);
        mirror(self.place.root(), &old.data(), &self.place.data(), Pass::WhileItRuns).map_err(copying)?;
        self.host.passed(Step::Copy, "copied");
        for (from, to) in &carried.programs {
            copy_program(from, to).map_err(copying)?;
        }
        write_whole(&self.place.settings(), carried.text().as_bytes(), 0o600).map_err(copying)?;
        self.host.passed(Step::Copy, "done");

        self.enter(operation, Step::Rehearse)?;
        self.rehearse_takeover(operation, record, old)?;
        self.host.passed(Step::Rehearse, "done");

        self.enter(operation, Step::Stop)?;
        self.host.enable(SERVICE)?;
        for folder in [
            self.outside.units.clone(),
            self.outside.units.join("default.target.wants"),
        ] {
            drop(sync_folder(&folder));
        }
        self.host.passed(Step::Stop, "enabled");
        if old.timer {
            self.host.stop(OLD_TIMER)?;
        }
        self.host.stop(OLD_SERVICE)?;
        if matches!(self.host.state(OLD_SERVICE), Service::Running | Service::Starting) {
            return Err(Problem::new(Code::Failed, "The old server didn't stop."));
        }
        self.host.passed(Step::Stop, "done");

        self.enter(operation, Step::Backup)?;
        mirror(self.place.root(), &old.data(), &self.place.data(), Pass::Stopped)
            .map_err(|error| failed("copy what changed last", &error))?;
        let copied = self.place.state().join(DATABASE_FILE);
        compare::settle(&copied).map_err(|error| {
            Problem::new(
                Code::UpdateBackupFailed,
                format!("The copied database is unsound: {error}."),
            )
        })?;
        self.host.passed(Step::Backup, "copied");
        let by = operation.to.clone();
        self.back_up(operation, record, &by)?;
        self.host.passed(Step::Backup, "done");
        Ok(())
    }

    fn take_its_place(&self, operation: &mut Operation, record: &mut Installation, old: &Old) -> Result<(), String> {
        let said = |problem: Problem| problem.message;
        let backup = operation
            .backup
            .clone()
            .ok_or("there is no copy from before the switch")?;
        if operation.step < Step::Start {
            self.enter(operation, Step::Switch).map_err(said)?;
            self.block_old().map_err(said)?;
            if self.host.state(OLD_SERVICE) == Service::Running {
                return Err("The old server started again by itself".to_owned());
            }
            self.host.passed(Step::Switch, "blocked");
            record.complete = true;
            record.took_over = Some(TookOver {
                old: old.clone(),
                backup: backup.clone(),
                since: crate::now(),
            });
            self.save(record).map_err(said)?;
            self.host.passed(Step::Switch, "done");
        }
        let just_started = operation.step < Step::Ready;
        if just_started {
            self.enter(operation, Step::Start).map_err(said)?;
            self.host.stop(SERVICE).map_err(said)?;
            self.host.start(SERVICE).map_err(said)?;
            self.host.passed(Step::Start, "done");
        }
        self.enter(operation, Step::Ready).map_err(said)?;
        if just_started {
            self.become_ready(record, &operation.to)?;
        } else {
            self.bring_up(record, &operation.to)?;
        }
        self.host.passed(Step::Ready, "done");
        self.enter(operation, Step::Compare).map_err(said)?;
        let before = self.place.backups().join(&backup).join("data").join(DATABASE_FILE);
        let found =
            compare::kept(&self.place.state().join(DATABASE_FILE), &before).map_err(|error| error.to_string())?;
        let missing: Vec<String> = found
            .iter()
            .filter(|row| row.missing > 0)
            .map(|row| format!("{} of {} {}", row.missing, row.before, row.what))
            .collect();
        if !missing.is_empty() {
            return Err(format!("After the switch these were missing: {}", missing.join(", ")));
        }
        self.check_reached(record, operation, old)?;
        self.host.passed(Step::Compare, "done");
        Ok(())
    }

    fn check_reached(&self, record: &Installation, operation: &Operation, old: &Old) -> Result<(), String> {
        if !old.reached {
            return Ok(());
        }
        let address = self.address(record).map_err(|problem| problem.message)?;
        let base = address.trim_end_matches("/reader/").to_owned();
        let expected = self.expected(&operation.to, base).map_err(|problem| problem.message)?;
        let since = Instant::now();
        while self.host.reach(&expected).is_err() {
            if since.elapsed() > ADDRESS_LIMIT {
                return Err("The secure address reached the old server but doesn't reach the new one".to_owned());
            }
            self.host.pause(PAUSE);
        }
        Ok(())
    }

    fn keep_takeover(&self, operation: &mut Operation, record: &mut Installation, old: &Old) -> Result<(), Problem> {
        self.enter(operation, Step::Keep)?;
        if old.timer {
            self.host.stop(OLD_TIMER)?;
            self.host.disable(OLD_TIMER)?;
        }
        self.host.passed(Step::Keep, "timer");
        let notes = self.finish_installing(record)?;
        operation.notes.extend(notes);
        operation.notes.push(self.keep_the_key());
        self.settle_running(operation, record)
    }

    fn keep_the_key(&self) -> Note {
        let words = format!(
            "Copy one file to another place, such as a USB stick: {}. The nightly backups don't hold it, and without it the sign-ins and connections saved in them can't be read. Copy the file as it is, and never show or send anyone what is in it.",
            self.place.key().display()
        );
        note(words, None, true)
    }

    fn leave_old(
        &self,
        operation: &mut Operation,
        record: &mut Installation,
        old: &Old,
        problem: Problem,
    ) -> Result<(), Problem> {
        let problem = as_undone(problem);
        operation.problem = Some(problem.clone());
        self.enter(operation, Step::Undo)?;
        self.unblock_old()?;
        let up = self.bring_old_up(old);
        self.host.passed(Step::Undo, "started");
        let clearing = |error: std::io::Error| failed("clear the copy", &error);
        remove::tree(self.place.root(), &self.place.data())?;
        remove_file(&self.place.settings()).map_err(clearing)?;
        remove::tree(self.place.root(), &self.place.work())?;
        remove::tree(self.place.root(), &self.place.backups().join(&operation.id))?;
        operation.backup = None;
        record.complete = false;
        record.took_over = None;
        self.save(record)?;
        self.host.disable(SERVICE)?;
        self.host.passed(Step::Undo, "cleared");
        let problem = match up {
            Ok(()) => problem,
            Err(why) => crate::run::down(&old.release, &why, &problem),
        };
        self.finish(operation, Some(problem))
    }

    fn fall_back(
        &self,
        operation: &mut Operation,
        record: &mut Installation,
        old: &Old,
        mut problem: Problem,
    ) -> Result<(), Problem> {
        operation.problem = Some(problem.clone());
        self.enter(operation, Step::GoBack)?;
        self.host.stop(SERVICE)?;
        let served = operation.trail.contains(&Step::Start);
        if served && record.took_over.is_some() {
            if operation.kept.is_none()
                && let Err(why) = self.hand_data_back(operation, record, old)
            {
                operation.notes.push(note(
                    format!("What changed after the switch wasn't brought back: {}", why.message),
                    None,
                    true,
                ));
            }
            self.put_new_away(operation)?;
        }
        problem.details.kept.clone_from(&operation.kept);
        problem.details.running = Some(old.release.clone());
        self.host.passed(Step::GoBack, "done");
        self.leave_old(operation, record, old, problem)
    }

    pub(super) fn bring_old_up(&self, old: &Old) -> Result<(), String> {
        let said = |problem: Problem| problem.message;
        if !matches!(self.host.state(OLD_SERVICE), Service::Running | Service::Starting) {
            self.host.start(OLD_SERVICE).map_err(said)?;
        }
        self.host.enable(OLD_SERVICE).map_err(said)?;
        if old.timer {
            self.host.enable(OLD_TIMER).map_err(said)?;
            self.host.start(OLD_TIMER).map_err(said)?;
        }
        let since = Instant::now();
        loop {
            let why = match self.host.ready(&old.here()) {
                Ok(()) => return Ok(()),
                Err(why) => why,
            };
            let stopped = matches!(
                self.host.state(OLD_SERVICE),
                Service::Failed | Service::Stopped | Service::Missing
            );
            if stopped || since.elapsed() > OLD_LIMIT {
                return Err(why);
            }
            self.host.pause(PAUSE);
        }
    }

    pub(super) fn put_new_away(&self, operation: &Operation) -> Result<(), Problem> {
        let kept = self.place.kept().join(&operation.id);
        let moving = |error: std::io::Error| failed("keep the new server's data", &error);
        for folder in [self.place.kept(), kept.clone()] {
            crate::files::private_folder(&folder).map_err(moving)?;
        }
        for from in [self.place.data(), self.place.settings()] {
            if let Some(name) = from.file_name()
                && from.exists()
            {
                fs::rename(&from, kept.join(name)).map_err(moving)?;
            }
        }
        sync_folder(&kept)
            .and_then(|()| sync_folder(self.place.root()))
            .map_err(moving)
    }
}

fn undone_before(operation: &Operation, otherwise: Problem) -> Problem {
    operation.problem.clone().unwrap_or(otherwise)
}

fn as_undone(problem: Problem) -> Problem {
    if problem.code == Code::TakeoverUndone || problem.code == Code::ServerDown {
        return problem;
    }
    let mut told = Problem::new(Code::TakeoverUndone, problem.message);
    told.details = problem.details;
    told
}
