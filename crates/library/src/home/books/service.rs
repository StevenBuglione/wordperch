use super::{Book, Connection, HashMap, KavitaProgress, Series, View};
use wordperch_store::Sqlite;

impl wordperch_library_api::home::books::Books<Sqlite> for crate::Library {
    #[inline]
    fn every_book(db: &Connection) -> rusqlite::Result<Vec<Book>> {
        super::every_book(db)
    }

    #[inline]
    fn index(books: &[Book]) -> (HashMap<&str, &Book>, HashMap<&str, Vec<&Book>>) {
        super::index(books)
    }

    #[inline]
    fn newest_series(
        db: &Connection,
        view: &View,
        limit: i64,
        only: Option<&[String]>,
    ) -> rusqlite::Result<Vec<(Series, Option<String>)>> {
        super::newest_series(db, view, limit, only)
    }

    #[inline]
    fn kavita_progress(
        db: &Connection,
        principal: &str,
        connection: &str,
    ) -> rusqlite::Result<Vec<(String, KavitaProgress)>> {
        super::kavita_progress(db, principal, connection)
    }

    #[inline]
    fn in_progress(db: &Connection, principal: &str, connection: &str) -> rusqlite::Result<Vec<String>> {
        super::in_progress(db, principal, connection)
    }
}
