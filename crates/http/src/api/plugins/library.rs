use crate::Services;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use wordperch_accounts_api::reader::Reader as _;

use wordperch_library::catalog::query;
use wordperch_library::offline;
use wordperch_plugins::{BookFacts, Caller, Library};
use wordperch_store::Store;

const SEEN_SECONDS: i64 = 600;

#[derive(Debug)]
pub(in crate::api) struct Books {
    store: Arc<Store>,
    active: fn(&rusqlite::Connection) -> wordperch_store::Result<Option<String>>,
    seen: Mutex<HashMap<(String, String), i64>>,
}

impl Books {
    pub(super) fn new<S: Services>(store: Arc<Store>) -> Self {
        Self {
            store,
            active: S::AccountsReader::active_connection,
            seen: Mutex::default(),
        }
    }

    pub(super) fn saw(&self, reader: &str, book: &str) {
        let now = wordperch_store::now();
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        seen.retain(|_, at| now - *at < SEEN_SECONDS);
        seen.insert((reader.to_owned(), book.to_owned()), now);
    }

    fn seen(&self, reader: &str, book: &str, now: i64) -> bool {
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&(reader.to_owned(), book.to_owned()))
            .is_some_and(|at| now - *at < SEEN_SECONDS)
    }

    fn find(&self, caller: &Caller, id: &str, now: i64) -> wordperch_store::Result<Option<BookFacts>> {
        self.store.read(|db| {
            let Some(connection) = (self.active)(db)? else {
                return Ok(None);
            };
            let allowed = match caller {
                Caller::Owner | Caller::Plugin => true,
                Caller::Reader(reader) => self.seen(reader, id, now) || offline::title(db, reader, id, now)?.is_some(),
            };
            if !allowed {
                return Ok(None);
            }
            Ok(query::book(db, &connection, id)?.map(|book| BookFacts {
                id: book.id,
                title: book.title,
                authors: book.writers.into_iter().map(|(_, name)| name).collect(),
            }))
        })
    }
}

impl Library for Books {
    fn book(&self, caller: &Caller, id: &str) -> Option<BookFacts> {
        match self.find(caller, id, wordperch_store::now()) {
            Ok(found) => found,
            Err(error) => {
                tracing::warn!(%error, "a plugin's book lookup failed");
                None
            }
        }
    }
}
