//! The books a plugin's `library` import reaches (`library:read`), as far as its caller may see them: the server's
//! [`Library`] seam (slice 6), replacing the host's `NoLibrary`.
//!
//! A reader's visibility is Kavita's to say, which needs a network round trip the import, called inside a plugin,
//! can't make. So for a reader the import finds a catalogue book only when the server checked their access to it:
//! this process within the last ten minutes (a view's book, a suggestion's book), or their library confirmed it for
//! offline reading within the grace period (`offline_access`). The owner and the plugin's own calls (schedules,
//! metadata lookups, hooks) find any book of the active library, which `library:read` grants the plugin.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use wordperch_accounts::reader;
use wordperch_library::catalog::query;
use wordperch_library::offline;
use wordperch_plugins::{BookFacts, Caller, Library};
use wordperch_store::Store;

/// How long a book the server checked for a reader stays reachable to plugins for them.
const SEEN_SECONDS: i64 = 600;

/// The active library's catalogue, as plugins' callers may see it.
#[derive(Debug)]
pub(in crate::api) struct Books {
    store: Arc<Store>,
    /// When this process last confirmed each reader's access to each book, by `(reader, book)`.
    seen: Mutex<HashMap<(String, String), i64>>,
}

impl Books {
    pub(super) fn new(store: Arc<Store>) -> Self {
        Self {
            store,
            seen: Mutex::default(),
        }
    }

    /// Records that the server confirmed `reader` may open `book` now.
    pub(super) fn saw(&self, reader: &str, book: &str) {
        let now = wordperch_accounts::now();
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

    fn find(&self, caller: &Caller, id: &str, now: i64) -> wordperch_accounts::Result<Option<BookFacts>> {
        self.store.read(|db| {
            let Some(connection) = reader::active_connection(db)? else {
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
        match self.find(caller, id, wordperch_accounts::now()) {
            Ok(found) => found,
            Err(error) => {
                tracing::warn!(%error, "a plugin's book lookup failed");
                None
            }
        }
    }
}
