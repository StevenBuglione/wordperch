pub mod query;
pub mod search;
mod service;
pub(crate) mod spot;
pub mod states;
pub mod sync;
pub mod text;

use rusqlite::{Connection, OptionalExtension as _};
use wordperch_store::CachedReads as _;

pub fn title(db: &Connection, book: &str) -> rusqlite::Result<String> {
    Ok(db
        .query_row_cached(
            "SELECT title FROM catalog_book WHERE book_id=?
             ORDER BY EXISTS(SELECT 1 FROM private_copy own WHERE own.id=copy_id) LIMIT 1",
            [book],
            |r| r.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten()
        .unwrap_or_else(|| wordperch_core::gone::book(wordperch_core::language::Language::English).to_owned()))
}

pub fn writers(db: &Connection, book: &str) -> rusqlite::Result<Vec<String>> {
    db.prepare_cached(
        "SELECT DISTINCT w.name FROM catalog_book b
            JOIN catalog_writer w ON w.connection_id=b.connection_id AND w.upstream_series=b.upstream_series AND w.upstream_chapter=b.upstream_chapter
            WHERE b.book_id=?1 AND (b.copy_id NOT IN (SELECT id FROM private_copy) OR NOT EXISTS (
                SELECT 1 FROM catalog_book o WHERE o.book_id=?1 AND o.copy_id NOT IN (SELECT id FROM private_copy)))
            ORDER BY w.name",
    )?
    .query_map([book], |r| r.get(0))?
    .collect()
}
