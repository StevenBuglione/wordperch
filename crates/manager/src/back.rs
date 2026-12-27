use std::fs;
use std::path::Path;

use serde::Deserialize;
use serde_json::Value;
use wordperch_manager_api::{Code, KeptWrites, Problem, Release, Step};
use wordperch_store::DATABASE_FILE;
use wordperch_store::replace::{WITHOUT_WRITES, applied, exchange};

use crate::files::{copy_synced, private_folder, remove_file};
use crate::operation::Operation;
use crate::record::Installation;
use crate::run::down;
use crate::{Host, Installer, SERVICE, failed, remove};

const LEFT_OUT: &str = "not-brought-back.txt";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Writes {
    Readers,
    Nobody,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AddedWrites {
    written: Option<u64>,
    #[serde(rename = "brought")]
    count: Option<u64>,
    #[serde(default)]
    left_out: Vec<String>,
    #[serde(default)]
    tvs_signed_out: u64,
    failed: Option<String>,
}

fn name_what_stays(kept: &Path, left_out: &[String]) -> std::io::Result<()> {
    let file = kept.join(LEFT_OUT);
    remove_file(&file)?;
    if left_out.is_empty() {
        return Ok(());
    }
    fs::write(file, format!("{}\n", left_out.join("\n")))
}

const LARGEST: u64 = 1024 * 1024 * 1024;

pub(crate) fn count(file: &Path) -> Option<u64> {
    if fs::metadata(file).ok()?.len() > LARGEST {
        return None;
    }
    let writes: Value = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
    let kinds = writes.get("kinds")?.as_object()?;
    let lists = kinds
        .values()
        .flat_map(|kind| ["changed", "removed"].map(|list| kind.get(list)));
    let total: usize = lists.flatten().filter_map(Value::as_array).map(Vec::len).sum();
    u64::try_from(total).ok()
}

impl<H: Host> Installer<H> {
    pub(crate) fn go_back(
        &self,
        operation: &mut Operation,
        record: &mut Installation,
        mut problem: Problem,
    ) -> Result<(), Problem> {
        operation.problem = Some(problem.clone());
        self.enter(operation, Step::GoBack)?;
        self.host.stop(SERVICE)?;
        let (newer, older) = (operation.to.clone(), operation.from.clone());
        self.return_to(operation, record, (&newer, &older), Writes::Nobody)?;
        problem.details.kept.clone_from(&operation.kept);
        problem.details.running = Some(older.clone());
        let problem = match self.bring_up(record, &older) {
            Ok(()) => problem,
            Err(why) => down(&older, &why, &problem),
        };
        self.host.passed(Step::GoBack, "started");
        record.set_aside(&newer);
        record.went_back_from = Some(newer);
        self.save(record)?;
        self.settle(operation, record, Some(problem))
    }

    pub(crate) fn run_rollback(&self, operation: &mut Operation, record: &mut Installation) -> Result<(), Problem> {
        let (newer, older) = (operation.from.clone(), operation.to.clone());
        if operation.step == Step::Undo {
            let why = operation
                .problem
                .clone()
                .unwrap_or_else(|| undone(&older, "it was interrupted"));
            return self.return_forward(operation, record, why);
        }
        if operation.step != Step::Keep {
            self.enter(operation, Step::Stop)?;
            self.host.stop(SERVICE)?;
            self.enter(operation, Step::GoBack)?;
            if let Err(problem) = self.return_to(operation, record, (&newer, &older), Writes::Readers) {
                return self.return_forward(operation, record, problem.at(Step::GoBack));
            }
            self.enter(operation, Step::Start)?;
            self.host.start(SERVICE)?;
            self.enter(operation, Step::Ready)?;
            if let Err(why) = self.become_ready(record, &older) {
                return self.return_forward(operation, record, undone(&older, &why).at(Step::Ready));
            }
            self.host.passed(Step::Ready, "done");
        }
        self.enter(operation, Step::Keep)?;
        record.previous = None;
        record.set_aside(&newer);
        record.went_back_from = Some(newer);
        let kept = operation.kept.as_ref();
        if kept.is_some_and(|kept| kept.brought.is_some() && !kept.left_out.is_empty())
            && !record.waiting.contains(&operation.id)
        {
            record.waiting.push(operation.id.clone());
        }
        self.save(record)?;
        self.host.passed(Step::Keep, "saved");
        self.settle_running(operation, record)
    }

    fn return_to(
        &self,
        operation: &mut Operation,
        record: &Installation,
        (newer, older): (&Release, &Release),
        since: Writes,
    ) -> Result<(), Problem> {
        if !self.manifest(older)?.opens(self.database()?) {
            self.return_data(operation, record, (newer, older), since)?;
        }
        self.point_to(older)?;
        self.host.passed(Step::GoBack, "switched");
        Ok(())
    }

    fn return_data(
        &self,
        operation: &mut Operation,
        record: &Installation,
        (newer, older): (&Release, &Release),
        since: Writes,
    ) -> Result<(), Problem> {
        let backup = operation
            .backup
            .as_ref()
            .ok_or_else(|| Problem::new(Code::NothingToGoBackTo, "There is no backup from before the update."))?;
        let backup = self.place.backups().join(backup);
        let data = backup.join("data");
        let kept = self.place.kept().join(&operation.id);
        let doing = |error: &std::io::Error| failed("put back your data", error);
        for folder in [self.place.kept(), kept.clone()] {
            private_folder(&folder).map_err(|error| doing(&error))?;
        }
        let file = kept.join("writes.json");
        remove_file(&file).map_err(|error| doing(&error))?;
        let work = self.clean_work()?;
        let ready = work.join("ready");
        let brought = match since {
            Writes::Readers => self.bring(record, newer, [&data, &ready, &file]),
            Writes::Nobody => None,
        };
        let untouched = ready.join(WITHOUT_WRITES);
        if untouched.exists() {
            fs::rename(&untouched, kept.join(WITHOUT_WRITES)).map_err(|error| doing(&error))?;
        }
        operation.kept = Some(match brought {
            Some(AddedWrites {
                written,
                count: Some(count),
                left_out,
                tvs_signed_out,
                ..
            }) => {
                self.host.passed(Step::GoBack, "brought");
                name_what_stays(&kept, &left_out).map_err(|error| doing(&error))?;
                KeptWrites {
                    folder: kept.display().to_string(),
                    file: Some(file.display().to_string()),
                    writes: written,
                    add_back: None,
                    brought: Some(count),
                    left_out,
                    tvs_signed_out,
                }
            }
            other => {
                let folders = [data.as_path(), &ready, &file, &kept];
                let mut saved = self.return_as_backed_up(record, (newer, older), folders, other.is_some())?;
                saved.tvs_signed_out = other.as_ref().map_or(0, |brought| brought.tvs_signed_out);
                let failed = other.and_then(|brought| brought.failed);
                saved.left_out.extend(
                    failed.map(|why| format!("What readers wrote since couldn't be added to the older version: {why}")),
                );
                saved
            }
        });
        self.note_down(operation)?;
        self.host.passed(Step::GoBack, "prepared");
        exchange(&self.place.state(), &ready.join(DATABASE_FILE), &kept)
            .map_err(|error| Problem::new(Code::Failed, format!("WordPerch couldn't put back your data: {error}.")))?;
        self.host.passed(Step::GoBack, "exchanged");
        put_back(&backup.join("plugins"), &self.place.plugins()).map_err(|error| doing(&error))
    }

    fn bring(&self, record: &Installation, newer: &Release, [data, ready, file]: [&Path; 3]) -> Option<AddedWrites> {
        let args = [
            "backup".into(),
            "go-back".into(),
            data.into(),
            ready.into(),
            file.into(),
        ];
        let run = self.server(record, newer, &args).ok()?;
        serde_json::from_str(&self.host.server(&run).ok()?).ok()
    }

    fn return_as_backed_up(
        &self,
        record: &Installation,
        (newer, older): (&Release, &Release),
        [data, ready, file, kept]: [&Path; 4],
        prepared: bool,
    ) -> Result<KeptWrites, Problem> {
        let ask = |words: [&str; 2], from: &Path, to: &Path| {
            [newer, older].iter().any(|release| {
                let args = [words[0].into(), words[1].into(), from.into(), to.into()];
                self.server(record, release, &args)
                    .is_ok_and(|run| self.host.server(&run).is_ok())
            })
        };
        let exported = file.exists() || ask(["backup", "export-since"], data, file);
        self.host.passed(Step::GoBack, "exported");
        let ready_now = prepared && ready.join(DATABASE_FILE).exists();
        if !ready_now {
            remove::tree(self.place.root(), ready)?;
        }
        if !ready_now && !ask(["backup", "return-to"], data, ready) {
            wordperch_store::snapshot::verify(data)
                .map_err(|error| Problem::new(Code::Failed, format!("The backup can't be used: {error}.")))?;
            remove::tree(self.place.root(), ready)?;
            private_folder(ready)
                .and_then(|()| copy_synced(&data.join(DATABASE_FILE), &ready.join(DATABASE_FILE), 0o600))
                .map_err(|error| failed("put back your data", &error))?;
        }
        let writes = count(file).filter(|_| exported);
        Ok(KeptWrites {
            folder: kept.display().to_string(),
            file: exported.then(|| file.display().to_string()),
            writes,
            add_back: (exported && writes != Some(0))
                .then(|| format!("wordperch backup import-writes {}", file.display())),
            brought: None,
            left_out: Vec::new(),
            tvs_signed_out: 0,
        })
    }

    fn return_forward(
        &self,
        operation: &mut Operation,
        record: &mut Installation,
        problem: Problem,
    ) -> Result<(), Problem> {
        operation.problem = Some(problem.clone());
        self.enter(operation, Step::Undo)?;
        self.host.stop(SERVICE)?;
        let newer = operation.from.clone();
        let kept = self.place.kept().join(&operation.id);
        let doing = |error: &std::io::Error| failed("bring back the newer data", error);
        let version = |folder: &Path| applied(folder).ok().flatten();
        if version(&kept).is_some() && version(&kept) != version(&self.place.state()) {
            let work = self.clean_work()?;
            let older = work.join("older");
            private_folder(&older)
                .and_then(|()| copy_synced(&kept.join(DATABASE_FILE), &work.join(DATABASE_FILE), 0o600))
                .map_err(|error| doing(&error))?;
            exchange(&self.place.state(), &work.join(DATABASE_FILE), &older).map_err(|error| {
                Problem::new(
                    Code::Failed,
                    format!("WordPerch couldn't bring back the newer data: {error}."),
                )
            })?;
        }
        self.host.passed(Step::Undo, "exchanged");
        self.point_to(&newer)?;
        operation.kept = None;
        let problem = match self.bring_up(record, &newer) {
            Ok(()) => {
                remove::tree(self.place.root(), &kept)?;
                problem
            }
            Err(why) => down(&newer, &why, &problem),
        };
        self.settle(operation, record, Some(problem))
    }
}

fn undone(older: &Release, why: &str) -> Problem {
    Problem::new(
        Code::RollbackUndone,
        format!("{} didn't become ready: {why}.", older.words()),
    )
}

fn put_back(from: &Path, to: &Path) -> std::io::Result<()> {
    if !from.is_dir() {
        return Ok(());
    }
    private_folder(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            put_back(&entry.path(), &target)?;
        } else if !target.exists() {
            copy_synced(&entry.path(), &target, 0o600)?;
        }
    }
    Ok(())
}
