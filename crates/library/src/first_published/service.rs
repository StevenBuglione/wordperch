use std::collections::HashMap;

use rusqlite::Connection;
use wordperch_library_api::catalog::query::View;
use wordperch_library_api::first_published::Learned;
use wordperch_store::Sqlite;

impl wordperch_library_api::first_published::FirstPublished<Sqlite> for crate::Library {
    #[inline]
    fn keep_first_published(db: &Connection, learned: Learned<'_>, now: i64) -> rusqlite::Result<()> {
        super::keep_first_published(db, learned, now)
    }

    #[inline]
    fn first_published(db: &Connection, books: &[&str]) -> rusqlite::Result<HashMap<String, i32>> {
        super::first_published(db, books)
    }

    #[inline]
    fn series_published(view: &View, db: &Connection) -> rusqlite::Result<HashMap<String, (i32, i32)>> {
        super::series_published(view, db)
    }
}
