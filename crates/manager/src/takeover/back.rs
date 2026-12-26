use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use wordperch_manager_api::{Change, Code, KeptWrites, Kind, Outcome, Problem, Step, Watch};
use wordperch_store::DATABASE_FILE;
use wordperch_store::compare;
use wordperch_store::replace::exchange;

use super::TookOver;
use super::old::Old;
use super::run::old_of;
use crate::back::count;
use crate::files::{private_folder, remove_file};
use crate::operation::Operation;
use crate::record::Installation;
use crate::{Host, Installer, OLD_SERVICE, OLD_TIMER, SERVICE, failed, remove};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Handed {
    access_kept: bool,
}

fn unusable(what: &str, why: &str) -> Problem {
    Problem::new(Code::GiveBackUndone, format!("{what}: {why}"))
}

impl<H: Host> Installer<H> {
    pub(crate) fn give_back_to_old(&self, dry_run: bool, watch: &dyn Watch) -> Result<Change, Problem> {
        self.host.check_services()?;
        let left = self.unfinished()?.is_some();
        if left {
            drop(self.alone(watch)?);
        }
        let record = self.record()?.filter(|record| record.complete);
        let (record, took) = record
            .and_then(|record| record.took_over.clone().map(|took| (record, took)))
            .ok_or_else(|| Problem::new(Code::NothingTakenOver, "There is no server from before to go back to."))?;
        let lock = self.alone(watch)?;
        self.check_old_folder(&took)?;
        if dry_run {
            return self.planned_return(&record, &took);
        }
        let current = self.current(&record)?;
        self.write_units()?;
        let mut operation = Operation::new(Kind::GiveBack, current, took.old.release.clone())?;
        operation.backup = Some(took.backup.clone());
        operation.old = Some(took.old);
        self.note_down(&operation)?;
        drop(lock);
        let done = self.hand_over(&operation.id, watch)?;
        if let Some(problem) = done.problem {
            return Err(problem);
        }
        let mut change = self.change(Outcome::GaveBack, Some(done.to));
        change.from = Some(done.from);
        change.kept = done.kept;
        change.notes = done.notes;
        Ok(change)
    }

    fn check_old_folder(&self, took: &TookOver) -> Result<(), Problem> {
        let old = &took.old;
        let there = old.start().is_file() && old.database_file().is_file() && self.is_blocked();
        let backup = self.place.backups().join(&took.backup).join("data").join(DATABASE_FILE);
        if there && backup.is_file() {
            return Ok(());
        }
        Err(Problem::new(
            Code::NothingTakenOver,
            format!("{} isn't as the takeover left it.", old.folder.display()),
        )
        .because("Going back needs the old folder, the file that keeps its service from starting, and the backup from the switch."))
    }

    fn before(&self, backup: &str) -> PathBuf {
        self.place.backups().join(backup).join("data")
    }

    fn planned_return(&self, record: &Installation, took: &TookOver) -> Result<Change, Problem> {
        let current = self.current(record)?;
        let work = self.clean_work()?;
        let data = self.before(&took.backup);
        let writes = work.join("writes.json");
        let tried = self
            .export(record, &data, &writes)
            .and_then(|written| self.prepare_old(record, &data, &work.join("ready")).map(|()| written));
        let left = compare::added(&self.place.state().join(DATABASE_FILE), &data.join(DATABASE_FILE));
        remove::tree(self.place.root(), &work)?;
        let written = tried?;
        let left = left.map_err(|error| unusable("What is new couldn't be counted", &error.to_string()))?;
        let mut change = self.change(Outcome::Planned, Some(took.old.release.clone()));
        change.plan = vec![
            format!("Stop {}", current.words()),
            format!(
                "Save what readers wrote since the switch ({written} in all) to a file, which the old server can read in"
            ),
            "Give the old server today's access: devices, keys, readers and roles taken away since stay away, and changed passwords stay changed".to_owned(),
            format!("Start {} from {}", took.old.release.words(), took.old.folder.display()),
            format!("Keep the new server's data in {}", self.place.kept().display()),
            "Bring back what readers deleted since the switch: the old server has its data from that moment".to_owned(),
        ];
        if !left.is_empty() {
            let shown: Vec<String> = left.iter().map(|(what, count)| format!("{count} {what}")).collect();
            change
                .plan
                .push(format!("Stays behind in the new data: {}", shown.join(", ")));
        }
        change.from = Some(current);
        Ok(change)
    }

    fn export(&self, record: &Installation, data: &Path, file: &Path) -> Result<u64, Problem> {
        remove_file(file).map_err(|error| failed("save what readers wrote", &error))?;
        let args = ["backup".into(), "export-since".into(), data.into(), file.into()];
        let run = self.server(record, &self.current(record)?, &args)?;
        self.host
            .server(&run)
            .map_err(|why| unusable("What readers wrote since the switch couldn't be saved", &why))?;
        count(file).ok_or_else(|| {
            unusable(
                "What readers wrote since the switch couldn't be saved",
                "it can't be read",
            )
        })
    }

    fn prepare_old(&self, record: &Installation, data: &Path, ready: &Path) -> Result<(), Problem> {
        let args = ["backup".into(), "hand-back".into(), data.into(), ready.into()];
        let run = self.server(record, &self.current(record)?, &args)?;
        let said = self
            .host
            .server(&run)
            .map_err(|why| unusable("The old server's data couldn't be prepared", &why))?;
        let handed: Handed = serde_json::from_str(&said)
            .map_err(|_| unusable("The old server's data couldn't be prepared", "its answer can't be read"))?;
        if handed.access_kept {
            Ok(())
        } else {
            Err(unusable(
                "Going back would reopen access that was taken away",
                "what was taken away since the switch couldn't be read",
            ))
        }
    }

    pub(super) fn hand_data_back(
        &self,
        operation: &mut Operation,
        record: &Installation,
        old: &Old,
    ) -> Result<(), Problem> {
        let backup = operation
            .backup
            .clone()
            .ok_or_else(|| unusable("The old server's data couldn't be prepared", "there is no backup"))?;
        let data = self.before(&backup);
        let kept = self.place.kept().join(&operation.id);
        let there = old.folder.join("kept").join(&operation.id);
        let doing = |error: std::io::Error| failed("prepare the old server's data", &error);
        for folder in [self.place.kept(), kept.clone(), old.folder.join("kept"), there.clone()] {
            private_folder(&folder).map_err(doing)?;
        }
        let file = kept.join("writes.json");
        let writes = self.export(record, &data, &file)?;
        self.host.passed(Step::GoBack, "exported");
        let ready = there.join("ready");
        remove::tree(&old.folder, &ready)?;
        self.prepare_old(record, &data, &ready)?;
        self.host.passed(Step::GoBack, "prepared");
        let aside = if there.join(DATABASE_FILE).exists() {
            there.join("again")
        } else {
            there
        };
        private_folder(&aside).map_err(doing)?;
        exchange(&old.state(), &ready.join(DATABASE_FILE), &aside)
            .map_err(|error| unusable("The old server's data couldn't be put in place", &error.to_string()))?;
        remove::tree(&old.folder, &ready)?;
        operation.kept = Some(KeptWrites {
            folder: kept.display().to_string(),
            file: Some(file.display().to_string()),
            writes: Some(writes),
            add_back: (writes > 0)
                .then(|| format!("{} backup import-writes {}", old.start().display(), file.display())),
            brought: None,
            left_out: Vec::new(),
            tvs_signed_out: 0,
        });
        self.note_down(operation)?;
        self.host.passed(Step::GoBack, "exchanged");
        Ok(())
    }

    pub(crate) fn run_give_back(&self, operation: &mut Operation) -> Result<(), Problem> {
        let mut record = self.record()?.ok_or_else(|| self.not_installed())?;
        let old = old_of(operation)?;
        let _quiet = old.quiet();
        if operation.step == Step::Undo {
            let problem = operation
                .problem
                .clone()
                .unwrap_or_else(|| unusable("Going back stopped", "it was interrupted"));
            return self.stay(operation, &mut record, &old, problem);
        }
        if operation.step != Step::Keep
            && let Err(problem) = self.hand_over_to_old(operation, &record, &old)
        {
            let step = operation.step;
            return self.stay(operation, &mut record, &old, problem.at(step));
        }
        self.enter(operation, Step::Keep)?;
        self.put_new_away(operation)?;
        self.host.passed(Step::Keep, "moved");
        record.complete = false;
        record.took_over = None;
        record.previous = None;
        self.save(&record)?;
        self.host.passed(Step::Keep, "saved");
        self.host.disable(SERVICE)?;
        remove::tree(self.place.root(), &self.place.work())?;
        self.finish(operation, None)
    }

    fn hand_over_to_old(&self, operation: &mut Operation, record: &Installation, old: &Old) -> Result<(), Problem> {
        self.enter(operation, Step::Stop)?;
        self.host.stop(SERVICE)?;
        self.host.stop(OLD_SERVICE)?;
        self.host.passed(Step::Stop, "done");
        self.enter(operation, Step::GoBack)?;
        if operation.kept.is_none() {
            self.hand_data_back(operation, record, old)?;
        }
        self.unblock_old()?;
        self.host.passed(Step::GoBack, "unblocked");
        self.enter(operation, Step::Start)?;
        self.bring_old_up(old)
            .map_err(|why| unusable("The server from before didn't become ready", &why))?;
        self.host.passed(Step::Start, "done");
        Ok(())
    }

    fn stay(
        &self,
        operation: &mut Operation,
        record: &mut Installation,
        old: &Old,
        problem: Problem,
    ) -> Result<(), Problem> {
        operation.problem = Some(problem.clone());
        self.enter(operation, Step::Undo)?;
        if old.timer {
            self.host.stop(OLD_TIMER)?;
            self.host.disable(OLD_TIMER)?;
        }
        self.host.stop(OLD_SERVICE)?;
        self.block_old()?;
        self.host.enable(SERVICE)?;
        self.host.passed(Step::Undo, "blocked");
        operation.kept = None;
        let current = self.current(record)?;
        let problem = match self.bring_up(record, &current) {
            Ok(()) => problem,
            Err(why) => crate::run::down(&current, &why, &problem),
        };
        let kept = self.place.kept().join(&operation.id);
        if fs::symlink_metadata(&kept).is_ok() {
            remove::tree(self.place.root(), &kept)?;
        }
        self.host.passed(Step::Undo, "started");
        self.finish(operation, Some(problem))
    }
}
