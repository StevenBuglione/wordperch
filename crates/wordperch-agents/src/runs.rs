//! The last runs of each agent program, for the owner (Kotlin `AgentRuns`, #175): what a run was for, when it
//! started, how long it took and how it ended. Kept in memory only, newest first, 20 per program. Never a reader, a
//! passage, a sign-in or anything a program printed.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use crate::supervisor::Clock;

/// One run as the owner sees it. `seconds` is `None` while it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentRun {
    pub kind: String,
    pub started_at: SystemTime,
    pub seconds: Option<i64>,
    pub outcome: String,
    pub reason: Option<String>,
}

/// What became of a sign-in a run refreshed (Kotlin `CredentialsOutcome`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialsOutcome {
    Refreshed,
    Discarded,
    Rejected,
    Failed,
}

#[derive(Debug)]
struct Entry {
    kind: String,
    started: SystemTime,
    ended: Option<SystemTime>,
    outcome: String,
    reason: Option<String>,
}

/// A run that is still going; [`AgentRuns::finish`] ends it.
#[derive(Debug, Clone)]
pub struct RunHandle(Arc<Mutex<Entry>>);

pub struct AgentRuns {
    clock: Clock,
    keep: usize,
    runs: Mutex<BTreeMap<String, VecDeque<Arc<Mutex<Entry>>>>>,
}

impl std::fmt::Debug for AgentRuns {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AgentRuns")
    }
}

impl Default for AgentRuns {
    fn default() -> Self {
        Self::new(Arc::new(SystemTime::now))
    }
}

fn whole_seconds(from: SystemTime, to: SystemTime) -> i64 {
    match to.duration_since(from) {
        Ok(d) => i64::try_from(d.as_secs()).unwrap_or(i64::MAX),
        // Java's Duration.getSeconds floors a negative span.
        Err(e) => {
            let d = e.duration();
            let whole = i64::try_from(d.as_secs()).unwrap_or(i64::MAX);
            if d.subsec_nanos() > 0 { -whole - 1 } else { -whole }
        }
    }
}

impl AgentRuns {
    pub fn new(clock: Clock) -> Self {
        Self {
            clock,
            keep: 20,
            runs: Mutex::new(BTreeMap::new()),
        }
    }

    /// The newest first.
    pub fn last(&self, program: &str) -> Vec<AgentRun> {
        let runs = self.runs.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        runs.get(program)
            .into_iter()
            .flatten()
            .map(|entry| {
                let e = entry.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                AgentRun {
                    kind: e.kind.clone(),
                    started_at: e.started,
                    seconds: e.ended.map(|end| whole_seconds(e.started, end)),
                    outcome: e.outcome.clone(),
                    reason: e.reason.clone(),
                }
            })
            .collect()
    }

    /// A run that never started, and why.
    pub fn refused(&self, program: &str, kind: &str, reason: &str) {
        let run = self.add(program, kind, None);
        self.finish(&run, "refused", Some(reason));
    }

    /// What became of a refreshed sign-in: only the outcome and when, never the file.
    pub fn credentials(&self, program: &str, outcome: CredentialsOutcome, reason: Option<&str>) {
        let run = self.add(program, "credentials", None);
        match outcome {
            CredentialsOutcome::Refreshed => self.finish(&run, "completed", None),
            CredentialsOutcome::Discarded => self.finish(&run, "discarded", None),
            CredentialsOutcome::Rejected => self.finish(&run, "refused", Some(reason.unwrap_or("Not a sign-in"))),
            CredentialsOutcome::Failed => {
                self.finish(&run, "failed", Some("The refreshed sign-in could not be saved"));
            }
        }
    }

    /// A run that has ended with `outcome` (`completed`, `stopped`, `failed`), from `started` to now.
    pub fn ended(&self, program: &str, kind: &str, started: SystemTime, outcome: &str, reason: Option<&str>) {
        let run = self.add(program, kind, Some(started));
        self.finish(&run, outcome, reason);
    }

    /// A run starting now; finish it with [`AgentRuns::exited`] or [`AgentRuns::finish`].
    pub fn started(&self, program: &str, kind: &str) -> RunHandle {
        self.add(program, kind, None)
    }

    /// Ends a run from its exit code: 0 completed, killed (137, 143 or unknown) stopped, anything else failed.
    pub fn exited(&self, run: &RunHandle, code: Option<i64>) {
        match code {
            Some(0) => self.finish(run, "completed", None),
            Some(137 | 143) | None => self.finish(run, "stopped", None),
            Some(other) => self.finish(run, "failed", Some(&format!("Exited with code {other}"))),
        }
    }

    fn add(&self, program: &str, kind: &str, started: Option<SystemTime>) -> RunHandle {
        let entry = Arc::new(Mutex::new(Entry {
            kind: kind.to_owned(),
            started: started.unwrap_or_else(|| (self.clock)()),
            ended: None,
            outcome: "running".to_owned(),
            reason: None,
        }));
        let mut runs = self.runs.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let list = runs.entry(program.to_owned()).or_default();
        list.push_front(Arc::clone(&entry));
        list.truncate(self.keep);
        RunHandle(entry)
    }

    pub fn finish(&self, run: &RunHandle, outcome: &str, reason: Option<&str>) {
        let mut entry = run.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        entry.reason = reason.map(|r| crate::take(r, 200));
        entry.ended = Some((self.clock)());
        outcome.clone_into(&mut entry.outcome);
    }
}
