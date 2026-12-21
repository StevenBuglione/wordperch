pub mod query;
pub mod search;
mod service;
pub mod states;
pub mod sync;
pub mod text;

use rusqlite::{Connection, OptionalExtension as _};
use wordperch_store::CachedReads as _;

pub fn title(db: &Connection, book: &str) -> rusqlite::Result<String> {
    Ok(db
        .query_row_cached("SELECT title FROM catalog_book WHERE book_id=? LIMIT 1", [book], |r| {
            r.get::<_, Option<String>>(0)
        })
        .optional()?
        .flatten()
        .unwrap_or_else(|| "A book no longer on the server".to_owned()))
}
