use std::time::Duration;

use bytes::Bytes;
use wordperch_backup_storage_api::{Failure, MOST_LISTED, Pending, Problem, Storage, Stored, Upload};

const LONGEST: Duration = Duration::from_mins(5);

#[derive(Debug, Clone, Copy)]
pub struct Pace(&'static [Duration]);

impl Pace {
    pub const PATIENT: Self = Self(&[
        Duration::from_secs(1),
        Duration::from_secs(5),
        Duration::from_secs(20),
        Duration::from_secs(60),
    ]);
    pub const QUICK: Self = Self(&[Duration::from_secs(1), Duration::from_secs(3)]);

    pub const fn of(waits: &'static [Duration]) -> Self {
        Self(waits)
    }
}

pub(super) struct Patient<'a> {
    storage: &'a dyn Storage,
    pace: Pace,
}

fn told(doing: &str, failure: &Failure) -> Problem {
    tracing::warn!(%failure, "The backup storage failed while {doing}");
    Problem::from(failure)
}

impl<'a> Patient<'a> {
    pub(super) const fn new(storage: &'a dyn Storage, pace: Pace) -> Self {
        Self { storage, pace }
    }

    async fn again<'b, T>(&self, ask: impl Fn() -> Pending<'b, T> + Send + Sync) -> Result<T, Failure> {
        for wait in self.pace.0 {
            let asked = match ask().await {
                Err(Failure::Busy(Some(seconds))) => Duration::from_secs(u64::from(seconds)).min(LONGEST),
                Err(Failure::Busy(None) | Failure::Unreachable | Failure::Failed(_)) => Duration::ZERO,
                ended => return ended,
            };
            tokio::time::sleep(asked.max(*wait)).await;
        }
        ask().await
    }

    pub(super) async fn store(&self, name: &str, bytes: Bytes) -> Result<(), Problem> {
        let asked = self.again(|| self.storage.store(name, bytes.clone())).await;
        asked.map_err(|failure| told("sending a file", &failure))
    }

    pub(super) async fn begin(&self, name: &str) -> Result<Upload, Problem> {
        let id = self.again(|| self.storage.begin(name)).await;
        Ok(Upload {
            id: id.map_err(|failure| told("starting an upload", &failure))?,
            name: name.to_owned(),
        })
    }

    pub(super) async fn add(&self, upload: &Upload, part: u32, bytes: Bytes) -> Result<String, Problem> {
        let asked = self.again(|| self.storage.add(upload, part, bytes.clone())).await;
        asked.map_err(|failure| told("sending a part", &failure))
    }

    pub(super) async fn finish(&self, upload: &Upload, receipts: &[String], size: u64) -> Result<(), Problem> {
        let failure = match self.again(|| self.storage.finish(upload, receipts)).await {
            Ok(()) => return Ok(()),
            Err(failure) => failure,
        };
        if failure == Failure::NotFound && self.size(&upload.name).await? == Some(size) {
            return Ok(());
        }
        Err(told("finishing an upload", &failure))
    }

    async fn size(&self, name: &str) -> Result<Option<u64>, Problem> {
        let files = self.all(name).await?;
        Ok(files.into_iter().find(|file| file.name == name).map(|file| file.size))
    }

    pub(super) async fn give_up(&self, upload: &Upload) -> Result<(), Problem> {
        let asked = self.again(|| self.storage.give_up(upload)).await;
        asked.map_err(|failure| told("giving up an upload", &failure))
    }

    pub(super) async fn unfinished(&self, prefix: &str) -> Result<Vec<Upload>, Problem> {
        let asked = self.again(|| self.storage.unfinished(prefix)).await;
        asked.map_err(|failure| told("looking for unfinished uploads", &failure))
    }

    pub(super) async fn read(&self, name: &str, offset: u64, length: u64) -> Result<Bytes, Problem> {
        let bytes = self
            .again(|| self.storage.read(name, offset, length))
            .await
            .map_err(|failure| told("reading a file", &failure))?;
        if u64::try_from(bytes.len()).is_ok_and(|read| read == length) {
            Ok(bytes)
        } else {
            Err(Problem::Changed)
        }
    }

    pub(super) async fn all(&self, prefix: &str) -> Result<Vec<Stored>, Problem> {
        let mut files: Vec<Stored> = Vec::new();
        let mut after: Option<String> = None;
        loop {
            let page = self
                .again(|| self.storage.list(prefix, after.as_deref(), MOST_LISTED))
                .await
                .map_err(|failure| told("listing its files", &failure))?;
            files.extend(page.files);
            if page.next.is_some() && page.next == after {
                return Err(Problem::Failed);
            }
            after = page.next;
            if after.is_none() {
                return Ok(files);
            }
        }
    }

    pub(super) async fn delete(&self, name: &str) -> Result<(), Problem> {
        let asked = self.again(|| self.storage.delete(name)).await;
        asked.map_err(|failure| told("deleting a file", &failure))
    }
}
