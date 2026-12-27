use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::sync::{Notify, watch};

const PATIENCE: Duration = Duration::from_mins(2);

#[derive(Default)]
pub(super) struct Running {
    stopped: AtomicBool,
    left: AtomicBool,
    wake: Notify,
    over: watch::Sender<bool>,
}

impl Running {
    fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.wake.notify_waiters();
        self.wake.notify_one();
    }

    fn leave(&self) {
        self.left.store(true, Ordering::SeqCst);
        self.stop();
    }

    pub(super) fn has_left(&self) -> bool {
        self.left.load(Ordering::SeqCst)
    }

    pub(super) fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }

    pub(super) async fn stopped(&self) {
        while !self.is_stopped() {
            self.wake.notified().await;
        }
    }
}

pub(super) struct TurnTaking {
    running: Mutex<HashMap<String, Arc<Running>>>,
    pub(super) patience: Duration,
}

impl Default for TurnTaking {
    fn default() -> Self {
        Self {
            running: Mutex::default(),
            patience: PATIENCE,
        }
    }
}

pub(super) struct Turn<'a> {
    taking: &'a TurnTaking,
    reader: String,
    pub(super) running: Arc<Running>,
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.taking.all().remove(&self.reader);
        self.running.over.send_replace(true);
    }
}

impl TurnTaking {
    fn all(&self) -> MutexGuard<'_, HashMap<String, Arc<Running>>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn stop(&self, reader: &str) {
        if let Some(running) = self.all().get(reader) {
            running.stop();
        }
    }

    pub(super) fn leave(&self, reader: &str) {
        if let Some(running) = self.all().get(reader) {
            running.leave();
        }
    }

    pub(super) fn busy(&self, reader: &str) -> bool {
        self.all().contains_key(reader)
    }

    pub(super) async fn next(&self, reader: &str) -> Option<Turn<'_>> {
        tokio::time::timeout(self.patience, self.wait(reader)).await.ok()
    }

    async fn wait(&self, reader: &str) -> Turn<'_> {
        loop {
            match self.take(reader) {
                Ok(turn) => return turn,
                Err(mut over) => drop(over.wait_for(|over| *over).await),
            }
        }
    }

    fn take(&self, reader: &str) -> Result<Turn<'_>, watch::Receiver<bool>> {
        let mut all = self.all();
        if let Some(current) = all.get(reader) {
            return Err(current.over.subscribe());
        }
        let running = Arc::new(Running::default());
        all.insert(reader.to_owned(), Arc::clone(&running));
        Ok(Turn {
            taking: self,
            reader: reader.to_owned(),
            running,
        })
    }
}
