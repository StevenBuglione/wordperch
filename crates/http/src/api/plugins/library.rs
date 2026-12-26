use crate::Services;
use crate::api::catalog::native;
use rusqlite::Connection;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use wordperch_accounts_api::reader::Reader as _;
use wordperch_accounts_api::upstream::Upstream as _;
use wordperch_folders_api::{Folders as _, NATIVE};
use wordperch_library_api::catalog::query::{Book, QueryCalls as _};
use wordperch_library_api::offline::Offline as _;
use wordperch_library_provider_api::LibrarySection;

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
            let found = match caller {
                Caller::ServerCode | Caller::Plugin => shared::<S>(db, id)?,
                Caller::Person { id: reader, .. } => self.opened_by::<S>(db, reader, id, now)?,
            };
            Ok(found.map(|book| BookFacts {
                id: book.id,
                title: book.title,
                authors: book.writers.into_iter().map(|(_, name)| name).collect(),
            }))
        })
    }
}

impl Books {
    fn opened_by<S: Services>(
        &self,
        db: &Connection,
        reader: &str,
        id: &str,
        now: i64,
    ) -> wordperch_store::Result<Option<Book>> {
        if self.seen(reader, id, now) || S::LibraryOffline::title(db, reader, id, now)?.is_some() {
            opened::<S>(db, reader, id, now)
        } else {
            Ok(None)
        }
    }
}

fn shared<S: Services>(db: &Connection, id: &str) -> wordperch_store::Result<Option<Book>> {
    if let Some(connection) = S::AccountsReader::active_connection(db)?
        && let Some(book) = S::LibraryCatalogQuery::book(db, &connection, id)?
    {
        return Ok(Some(book));
    }
    in_folders::<S>(db, &S::Folders::sections(db)?, id)
}

fn opened<S: Services>(db: &Connection, reader: &str, id: &str, now: i64) -> wordperch_store::Result<Option<Book>> {
    for connection in S::AccountsUpstream::sources_of(db, reader, now)? {
        let book = if connection == NATIVE {
            in_folders::<S>(db, &native::sections::<S>(db, reader)?, id)?
        } else {
            S::LibraryCatalogQuery::book(db, &connection, id)?
        };
        if book.is_some() {
            return Ok(book);
        }
    }
    Ok(None)
}

fn in_folders<S: Services>(
    db: &Connection,
    sections: &[LibrarySection],
    id: &str,
) -> wordperch_store::Result<Option<Book>> {
    if native::held::<S>(db, sections, &[id.to_owned()])?.is_empty() {
        return Ok(None);
    }
    Ok(S::LibraryCatalogQuery::book(db, NATIVE, id)?)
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

#[cfg(test)]
mod tests;
