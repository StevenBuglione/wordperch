use std::collections::BTreeMap;
use std::pin::pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use futures_util::future::{Either, select};
use tokio::sync::watch;
use wordperch_contract::types as t;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Waiting,
    Downloading { received: u64, total: Option<u64> },
    Building,
    Checking,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cancelled;

#[derive(Debug)]
struct Running {
    phase: Phase,
    stop: watch::Sender<bool>,
}

#[derive(Debug, Default)]
struct Entry {
    queued: bool,
    running: Option<Running>,
}

impl Entry {
    fn phase(&self) -> Option<Phase> {
        let running = self.running.as_ref().filter(|running| !*running.stop.borrow());
        let waiting = self.queued.then_some(Phase::Waiting);
        running.map(|running| running.phase).or(waiting)
    }
}

#[derive(Debug, Default)]
pub struct Installs {
    programs: Mutex<BTreeMap<String, Entry>>,
    finished: AtomicU64,
}

impl Installs {
    fn programs(&self) -> MutexGuard<'_, BTreeMap<String, Entry>> {
        self.programs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn queue(&self, program: &str) -> bool {
        let mut programs = self.programs();
        let entry = programs.entry(program.to_owned()).or_default();
        !std::mem::replace(&mut entry.queued, true)
    }

    pub fn queued(&self, program: &str) -> bool {
        self.programs().get(program).is_some_and(|entry| entry.queued)
    }

    pub fn settle(&self, program: &str) {
        if let Some(entry) = self.programs().get_mut(program) {
            entry.queued = false;
        }
        self.finished.fetch_add(1, Ordering::Relaxed);
    }

    pub fn start(self: &Arc<Self>, program: &str) -> Install {
        self.running(&mut self.programs(), program)
    }

    pub fn start_queued(self: &Arc<Self>, program: &str) -> Option<Install> {
        let mut programs = self.programs();
        let queued = programs.get(program).is_some_and(|entry| entry.queued);
        queued.then(|| self.running(&mut programs, program))
    }

    fn running(self: &Arc<Self>, programs: &mut BTreeMap<String, Entry>, program: &str) -> Install {
        let (stop, stopped) = watch::channel(false);
        let running = Running {
            phase: Phase::Waiting,
            stop,
        };
        let entry = Entry {
            queued: false,
            running: Some(running),
        };
        programs.insert(program.to_owned(), entry);
        Install {
            installs: Arc::clone(self),
            program: program.to_owned(),
            stopped,
        }
    }

    pub fn cancel(&self, program: &str) {
        if let Some(entry) = self.programs().get_mut(program) {
            entry.queued = false;
            if let Some(running) = &entry.running {
                running.stop.send_replace(true);
            }
        }
    }

    pub fn finished(&self) -> u64 {
        self.finished.load(Ordering::Relaxed)
    }

    pub fn phases(&self) -> BTreeMap<String, Phase> {
        self.programs()
            .iter()
            .filter_map(|(program, entry)| Some((program.clone(), entry.phase()?)))
            .collect()
    }
}

#[derive(Debug)]
pub struct Install {
    installs: Arc<Installs>,
    program: String,
    stopped: watch::Receiver<bool>,
}

impl Install {
    pub fn unwatched() -> Self {
        Arc::new(Installs::default()).start("")
    }

    pub fn reach(&self, phase: Phase) {
        let mut programs = self.installs.programs();
        let entry = programs.get_mut(&self.program);
        if let Some(running) = entry.and_then(|entry| entry.running.as_mut()) {
            running.phase = phase;
        }
    }

    pub fn cancelled(&self) -> bool {
        *self.stopped.borrow()
    }

    pub async fn unless_cancelled<F: Future>(&self, work: F) -> Result<F::Output, Cancelled> {
        let mut stopped = self.stopped.clone();
        let stop = async move {
            if stopped.wait_for(|stopped| *stopped).await.is_err() {
                std::future::pending::<()>().await;
            }
        };
        match select(pin!(stop), pin!(work)).await {
            Either::Left(((), _)) => Err(Cancelled),
            Either::Right((done, _)) => Ok(done),
        }
    }
}

impl Drop for Install {
    fn drop(&mut self) {
        if let Some(entry) = self.installs.programs().get_mut(&self.program) {
            entry.running = None;
        }
        self.installs.finished.fetch_add(1, Ordering::Relaxed);
    }
}

pub(crate) fn view(phase: Phase) -> t::HarnessInstall {
    let bytes = |count: u64| i64::try_from(count).unwrap_or(i64::MAX);
    let (phase, received, total) = match phase {
        Phase::Waiting => (t::HarnessInstallPhase::Waiting, None, None),
        Phase::Downloading { received, total } => (
            t::HarnessInstallPhase::Downloading,
            Some(bytes(received)),
            total.map(bytes),
        ),
        Phase::Building => (t::HarnessInstallPhase::Building, None, None),
        Phase::Checking => (t::HarnessInstallPhase::Checking, None, None),
    };
    t::HarnessInstall { phase, received, total }
}
