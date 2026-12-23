mod check;
mod fetch;
mod layout;
mod patient;
mod pull;
mod push;
mod record;
mod send;
mod tidy;

use std::sync::atomic::{AtomicU64, Ordering};

use wordperch_backup_storage_api::{Problem, Watch};
use wordperch_crypto::Error;

pub use check::check;
pub use fetch::{STAGING, fetch, find};
pub(crate) use layout::new_id;
pub use patient::Pace;
pub use send::send;
pub use tidy::tidy;

const fn sealing(_: &Error) -> Problem {
    Problem::Failed
}

async fn apart<T: Send + 'static>(work: impl FnOnce() -> Result<T, Problem> + Send + 'static) -> Result<T, Problem> {
    tokio::task::spawn_blocking(work)
        .await
        .unwrap_or(Err(Problem::Unreadable))
}

struct Tally<'a> {
    watch: Option<&'a dyn Watch>,
    done: AtomicU64,
    total: u64,
}

impl<'a> Tally<'a> {
    const fn silent() -> Self {
        Self {
            watch: None,
            done: AtomicU64::new(0),
            total: 0,
        }
    }

    fn new(watch: &'a dyn Watch, total: u64) -> Self {
        watch.moved(0, total);
        Self {
            watch: Some(watch),
            done: AtomicU64::new(0),
            total,
        }
    }

    fn add(&self, bytes: u64) {
        let done = self.done.fetch_add(bytes, Ordering::Relaxed).saturating_add(bytes);
        if let Some(watch) = self.watch {
            watch.moved(done.min(self.total), self.total);
        }
    }
}
