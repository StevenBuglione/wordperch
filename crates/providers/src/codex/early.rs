use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{Mutex, OwnedMutexGuard};

use super::{Inner, PROVIDER, lock};
use crate::{Failure, Problem};

pub(super) struct Claim {
    pub(super) guard: OwnedMutexGuard<()>,
    pub(super) made: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Purpose {
    Answer,
    Call,
}

type Kept = Arc<Mutex<Option<OwnedMutexGuard<()>>>>;

#[derive(Default)]
pub(super) struct Early(std::sync::Mutex<std::collections::HashMap<String, Kept>>);

impl Early {
    fn of(&self, reader: &str) -> Option<Kept> {
        lock(&self.0).get(reader).cloned()
    }

    fn forget(&self, reader: &str, kept: &Kept) {
        let mut all = lock(&self.0);
        if all.get(reader).is_some_and(|known| Arc::ptr_eq(known, kept)) {
            all.remove(reader);
        }
    }

    async fn take(&self, reader: &str) -> Option<OwnedMutexGuard<()>> {
        let kept = self.of(reader)?;
        let taken = kept.lock().await.take();
        self.forget(reader, &kept);
        taken
    }
}

impl Inner {
    fn step_of(&self, reader: &str) -> Arc<Mutex<()>> {
        Arc::clone(lock(&self.steps).entry(reader.to_owned()).or_default())
    }

    pub(super) async fn claim(&self, reader: &str) -> Result<Claim, Failure> {
        if let Some(guard) = self.early.take(reader).await {
            return Ok(Claim { guard, made: true });
        }
        let guard = self
            .step_of(reader)
            .try_lock_owned()
            .map_err(|_| Failure::with(Problem::Unavailable, "another ChatGPT step is running for this reader"))?;
        Ok(Claim { guard, made: false })
    }

    pub(super) async fn claim_within(&self, reader: &str, limit: Duration) -> Option<OwnedMutexGuard<()>> {
        let waiting = async {
            match self.early.take(reader).await {
                Some(guard) => guard,
                None => self.step_of(reader).lock_owned().await,
            }
        };
        tokio::time::timeout(limit, waiting).await.ok()
    }

    pub(super) fn stand_by(self: &Arc<Self>, reader: &str, purpose: Purpose) {
        let Ok(guard) = self.step_of(reader).try_lock_owned() else {
            return;
        };
        let kept: Kept = Arc::default();
        let Ok(mut slot) = Arc::clone(&kept).try_lock_owned() else {
            return;
        };
        lock(&self.early.0).insert(reader.to_owned(), Arc::clone(&kept));
        let (inner, reader) = (Arc::clone(self), reader.to_owned());
        tokio::spawn(async move {
            if inner.prepare_home(&reader, purpose).await {
                *slot = Some(guard);
                drop(slot);
                tokio::time::sleep(inner.times.unused).await;
                inner.clear_unused(&reader, &kept).await;
            } else {
                drop(guard);
                drop(slot);
            }
            inner.early.forget(&reader, &kept);
        });
    }

    async fn prepare_home(&self, reader: &str, purpose: Purpose) -> bool {
        let allowed = purpose == Purpose::Answer || matches!(self.vault.voice(reader).await, Ok(None));
        if !allowed || self.vault.state(reader).await.as_deref() != Some("linked") {
            return false;
        }
        let Ok(containers) = self.pinned().await else {
            return false;
        };
        let (made, ()) = tokio::join!(containers.stand_by(reader), self.hosting.desk.stand_by(PROVIDER));
        if let Err(problem) = &made {
            tracing::warn!(%problem, "ChatGPT's home could not be prepared early");
            drop(containers.remove_volume(reader).await);
        }
        made.is_ok()
    }

    async fn clear_unused(&self, reader: &str, kept: &Kept) {
        let mut slot = kept.lock().await;
        let Some(guard) = slot.take() else { return };
        if let Ok(containers) = self.pinned().await {
            drop(containers.remove_volume(reader).await);
        }
        drop(guard);
    }
}
