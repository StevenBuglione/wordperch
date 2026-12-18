//! What the catalogue says about a book, for the stores that name one (Kotlin `ReaderAccountStore.title`).

pub mod query;
pub mod search;
pub mod states;
pub mod sync;
pub mod text;

use rusqlite::{Connection, OptionalExtension as _};

/// A book's title, or the words Kotlin shows for a book the catalogue no longer has.
pub fn title(db: &Connection, book: &str) -> rusqlite::Result<String> {
    Ok(db
        .query_row("SELECT title FROM catalog_book WHERE book_id=? LIMIT 1", [book], |r| {
            r.get::<_, Option<String>>(0)
        })
        .optional()?
        .flatten()
        .unwrap_or_else(|| "A book no longer on the server".to_owned()))
}
