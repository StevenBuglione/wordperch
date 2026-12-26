use rusqlite::Connection;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_accounts_api::upstream::Upstream as _;
use wordperch_folders_api::{Folders as _, NATIVE};
use wordperch_library_api::catalog::query::{QueryCalls as _, View};
use wordperch_library_api::catalog::sync::Sync as _;
use wordperch_library_api::copies::Copies as _;
use wordperch_store::{Result, now};

use crate::Services;
use crate::api::access::granted;
use crate::api::cover_checks::view_of;

pub(super) fn may_open<S: Services>(db: &Connection, books: &[String]) -> Result<Vec<String>> {
    let readers = S::AccountsReader::current_readers(db)?;
    if readers.is_empty() {
        return Ok(Vec::new());
    }
    let mut open = Vec::new();
    for book in books {
        if !S::LibraryCopies::private(db, book)? {
            open.push(book.clone());
        }
    }
    let main = S::AccountsReader::active_connection(db)?;
    for reader in readers {
        if open.is_empty() {
            break;
        }
        let Some(view) = shelves_of::<S>(db, &reader, main.as_deref())? else {
            return Ok(Vec::new());
        };
        open = S::LibraryCatalogQuery::view_whole_books(&view, db, &open)?;
    }
    Ok(open)
}

fn shelves_of<S: Services>(db: &Connection, reader: &str, main: Option<&str>) -> Result<Option<View>> {
    let source = main.unwrap_or(NATIVE);
    if !S::AccountsUpstream::sources_of(db, reader, now())?
        .iter()
        .any(|reached| reached == source)
    {
        return Ok(None);
    }
    let (sections, age) = if main.is_some() {
        let Some(libraries) = S::LibraryCatalogSync::libraries(db, reader, source)? else {
            return Ok(None);
        };
        let limit = S::LibraryCatalogSync::state(db, reader, source)?.and_then(|state| state.limit);
        (libraries, limit)
    } else {
        let shared = S::Folders::sections(db)?;
        (shared.into_iter().map(|section| section.id).collect(), None)
    };
    let granted = granted::<S>(db, reader, None)?.libraries;
    let sections = S::AccountsUpstream::scoped_sections(granted.as_deref(), source, &sections);
    Ok(Some(view_of(source, reader, &sections, age)))
}
