use workspace_hack as _;

mod choices;
mod copies;

use std::path::Path;

use wordperch_backup_storage_api::{Copier, Fetched, Found, Job, Problem, Sent, Set, Storage, Watch};
use wordperch_crypto::copies::RecoveryKey;

pub use copies::{Pace, check, clear, fetch, find, send, tidy};

#[derive(Debug, Clone, Copy, Default)]
pub struct BackupStorage;

impl Copier for BackupStorage {
    fn clear(folder: &Path) {
        clear(folder);
    }

    async fn check(storage: &dyn Storage) -> Result<(), Problem> {
        check(storage).await
    }

    async fn send(storage: &dyn Storage, job: Job<'_>) -> Result<Sent, Problem> {
        send(storage, job, Pace::PATIENT).await
    }

    async fn tidy(storage: &dyn Storage, set: &Set, former: &[Set], done: &Sent) -> Result<Vec<String>, Problem> {
        tidy(storage, set, former, done, Pace::PATIENT).await
    }

    async fn find(storage: &dyn Storage, key: &RecoveryKey) -> Result<Vec<Found>, Problem> {
        find(storage, key, Pace::QUICK).await
    }

    async fn fetch(
        storage: &dyn Storage,
        key: &RecoveryKey,
        copy: &str,
        folder: &Path,
        watch: &dyn Watch,
    ) -> Result<Fetched, Problem> {
        fetch(storage, key, copy, folder, watch, Pace::PATIENT).await
    }
}
