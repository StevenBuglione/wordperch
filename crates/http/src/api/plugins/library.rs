use crate::Services;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use wordperch_accounts_api::reader::Reader as _;
use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_library_api::offline::Offline as _;

use wordperch_plugins_api::library::{BookFacts, Caller, Library};
use wordperch_store::Store;

const SEEN_SECONDS: i64 = 600;

#[derive(Debug)]
pub(in crate::api) struct Books {
    store: Arc<Store>,
    finder: fn(&Books, &Caller, &str, i64) -> wordperch_store::Result<Option<BookFacts>>,
    seen: Mutex<HashMap<(String, String), i64>>,
}

impl Books {
    pub(super) fn new<S: Services>(store: Arc<Store>) -> Self {
        Self {
            store,
            finder: Self::find::<S>,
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

    fn find<S: Services>(&self, caller: &Caller, id: &str, now: i64) -> wordperch_store::Result<Option<BookFacts>> {
        self.store.read(|db| {
            let Some(connection) = S::AccountsReader::active_connection(db)? else {
                return Ok(None);
            };
            let allowed = match caller {
                Caller::ServerCode | Caller::Plugin => true,
                Caller::Person { id: reader, .. } => {
                    self.seen(reader, id, now) || S::LibraryOffline::title(db, reader, id, now)?.is_some()
                }
            };
            if !allowed {
                return Ok(None);
            }
            Ok(
                S::LibraryCatalogQuery::book(db, &connection, id)?.map(|book| BookFacts {
                    id: book.id,
                    title: book.title,
                    authors: book.writers.into_iter().map(|(_, name)| name).collect(),
                }),
            )
        })
    }
}

impl Library for Books {
    fn book(&self, caller: &Caller, id: &str) -> Option<BookFacts> {
        match (self.finder)(self, caller, id, wordperch_store::now()) {
            Ok(found) => found,
            Err(error) => {
                tracing::warn!(%error, "a plugin's book lookup failed");
                None
            }
        }
    }
}
