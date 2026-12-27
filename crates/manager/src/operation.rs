use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use wordperch_manager_api::{
    Code, KeptWrites, Kind, Note, Operation as Shown, Problem, Progress, Release, Service, Step, Watch,
};

use crate::files::{read_record, write_record};
use crate::record::unreadable;
use crate::{Host, Installer, Lock, UPDATER, failed};

const FORMAT: u32 = 1;
const LOOK_AGAIN: Duration = Duration::from_millis(200);
const PATIENCE: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each one is a separate fact in the file on disk"
)]
pub(crate) struct Operation {
    pub(crate) format: u32,
    pub(crate) id: String,
    pub(crate) kind: Kind,
    pub(crate) step: Step,
    pub(crate) begun: bool,
    pub(crate) finished: bool,
    pub(crate) failures: u32,
    pub(crate) from: Release,
    pub(crate) to: Release,
    pub(crate) was_running: bool,
    pub(crate) bundle: Option<PathBuf>,
    pub(crate) manifest_sha256: Option<String>,
    pub(crate) unsigned: bool,
    pub(crate) backup: Option<String>,
    pub(crate) started_at: i64,
    pub(crate) trail: Vec<Step>,
    pub(crate) kept: Option<KeptWrites>,
    pub(crate) notes: Vec<Note>,
    pub(crate) problem: Option<Problem>,
    #[serde(default)]
    pub(crate) finished_at: Option<i64>,
    #[serde(default)]
    pub(crate) asked: Option<Asked>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) old: Option<crate::takeover::Old>,
    #[serde(default)]
    pub(crate) returned: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Asked {
    pub(crate) request: String,
    pub(crate) automatic: bool,
}

impl Operation {
    pub(crate) fn new(kind: Kind, from: Release, to: Release) -> Result<Self, Problem> {
        let mut random = [0_u8; 4];
        getrandom::fill(&mut random)
            .map_err(|error| failed("name the change", &std::io::Error::other(error.to_string())))?;
        let started_at = crate::now();
        Ok(Self {
            format: FORMAT,
            id: format!("{started_at}-{}", crate::bundle::hex(&random)),
            kind,
            step: Step::Check,
            begun: false,
            finished: false,
            failures: 0,
            from,
            to,
            was_running: true,
            bundle: None,
            manifest_sha256: None,
            unsigned: false,
            backup: None,
            started_at,
            trail: Vec::new(),
            kept: None,
            notes: Vec::new(),
            problem: None,
            finished_at: None,
            asked: None,
            old: None,
            returned: 0,
        })
    }

    pub(crate) fn shown(&self) -> Shown {
        Shown {
            kind: self.kind,
            step: self.step,
            finished: self.finished,
            from: Some(self.from.clone()),
            to: self.to.clone(),
            started_at: self.started_at,
            problem: self.problem.clone(),
        }
    }

    fn words(&self) -> &'static str {
        match self.kind {
            Kind::Update => "an update",
            Kind::Rollback => "a rollback",
            Kind::Install => "an install",
            Kind::Setup => "setup",
            Kind::Takeover => "a takeover",
            Kind::GiveBack => "going back to the server from before",
        }
    }
}

impl<H: Host> Installer<H> {
    pub(crate) fn operation(&self) -> Result<Option<Operation>, Problem> {
        let path = self.place.operation();
        let found: Option<Operation> =
            read_record(&path).map_err(|error| unreadable(&path.display().to_string(), &error))?;
        match found {
            Some(operation) if operation.format > FORMAT => {
                Err(unreadable(&path.display().to_string(), &"a newer manager wrote it"))
            }
            found => Ok(found),
        }
    }

    pub(crate) fn unfinished(&self) -> Result<Option<Operation>, Problem> {
        Ok(self.operation()?.filter(|operation| !operation.finished))
    }

    pub(crate) fn note_down(&self, operation: &Operation) -> Result<(), Problem> {
        write_record(&self.place.operation(), operation).map_err(|error| failed("write down its progress", &error))?;
        self.tell_change(operation);
        Ok(())
    }

    pub(crate) fn enter(&self, operation: &mut Operation, step: Step) -> Result<(), Problem> {
        operation.step = step;
        operation.begun = true;
        operation.trail.push(step);
        self.note_down(operation)?;
        self.host.passed(step, "entered");
        Ok(())
    }

    pub(crate) fn finish(&self, operation: &mut Operation, problem: Option<Problem>) -> Result<(), Problem> {
        operation.problem = problem;
        operation.finished = true;
        operation.finished_at = Some(crate::now());
        if operation.problem.is_none() {
            operation.step = Step::Done;
            operation.trail.push(Step::Done);
        }
        self.note_down(operation)
    }

    pub(crate) fn busy(&self) -> Problem {
        let running = self.unfinished().ok().flatten();
        let what = running.as_ref().map_or("another change", Operation::words);
        let mut problem = Problem::new(Code::Busy, format!("WordPerch is busy with {what}."));
        if let Some(operation) = running {
            problem.message = format!("WordPerch is busy with {what}: {}.", operation.step.words());
            problem.details.step = Some(operation.step);
            problem.details.running = Some(operation.to);
        }
        problem
    }

    pub(crate) fn alone(&self, watch: &dyn Watch) -> Result<Lock, Problem> {
        let take = || Lock::alone(&self.place.lock()).map_err(|error| failed("lock the installation", &error));
        let lock = take()?.ok_or_else(|| self.busy())?;
        let Some(left) = self.unfinished()? else {
            return Ok(lock);
        };
        drop(lock);
        self.hand_over(&left.id, watch)?;
        take()?.ok_or_else(|| self.busy())
    }

    pub(crate) fn hand_over(&self, id: &str, watch: &dyn Watch) -> Result<Operation, Problem> {
        self.host.start(UPDATER)?;
        let mut told = 0;
        let mut quiet_since = Instant::now();
        loop {
            let operation = self
                .operation()?
                .filter(|operation| operation.id == id)
                .ok_or_else(|| unreadable("the change it just began", &"another one took its place"))?;
            for step in operation.trail.iter().skip(told) {
                watch.told(&Progress::of(operation.kind, *step));
            }
            if told != operation.trail.len() {
                quiet_since = Instant::now();
            }
            told = operation.trail.len();
            if operation.finished {
                return Ok(operation);
            }
            let working = matches!(self.host.state(UPDATER), Service::Running | Service::Starting);
            if working {
                quiet_since = Instant::now();
            } else if quiet_since.elapsed() > PATIENCE {
                return Err(Problem::new(Code::Failed, "The change stopped before it finished.")
                    .because("The service that carries it out isn't running. It continues when the server next starts.")
                    .fixed_by(format!("journalctl --user -u {UPDATER}")));
            }
            self.host.pause(LOOK_AGAIN);
        }
    }
}
