use rusqlite::Transaction;
use wordperch_store::Result;

use super::{Noted, ReaderProviders};
use crate::keys::Keys;

pub(super) type NotedFn = fn(&Transaction<'_>, &str, &str, Noted, i64) -> Result<()>;

impl ReaderProviders {
    #[must_use]
    pub fn noting(mut self, keys: Keys) -> Self {
        self.noted = Some(keys.noted);
        self
    }

    pub(super) fn note(&self, reader: &str, what: Noted) {
        let (Some(noted), Some(store)) = (self.noted, &self.store) else {
            return;
        };
        let time = (self.now)();
        if let Err(problem) = store.write(|tx| noted(tx, reader, self.id(), what, time)) {
            tracing::warn!(provider = self.id(), %problem, "a sign-in or sign-out could not be recorded");
        }
    }
}
