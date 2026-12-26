use std::collections::HashMap;

use rusqlite::Connection;
use wordperch_library_api::catalog::query::View;
use wordperch_library_api::recordings::Recording;
use wordperch_store::Sqlite;

impl wordperch_library_api::recordings::Recordings<Sqlite> for crate::Library {
    #[inline]
    fn recordings(
        db: &Connection,
        view: &View,
        principal: &str,
        books: &[&str],
    ) -> rusqlite::Result<HashMap<String, Recording>> {
        super::recordings(db, view, principal, books)
    }

    #[inline]
    fn audiobooks_of(db: &Connection, book: &str) -> rusqlite::Result<Vec<String>> {
        super::audiobooks_of(db, book)
    }

    #[inline]
    fn book_of(db: &Connection, audiobook: &str) -> rusqlite::Result<Option<String>> {
        super::book_of(db, audiobook)
    }

    #[inline]
    fn recorded(db: &Connection, view: &View) -> rusqlite::Result<Vec<String>> {
        super::recorded(db, view)
    }

    #[inline]
    fn listening(db: &Connection, view: &View, principal: &str) -> rusqlite::Result<Vec<(String, i64)>> {
        super::listening(db, view, principal)
    }
}
