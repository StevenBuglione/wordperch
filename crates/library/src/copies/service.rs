use super::{Connection, Copy, Result};
use wordperch_library_api::catalog::query::View;
use wordperch_library_api::copies::{Gone, Held};
use wordperch_store::Sqlite;

impl wordperch_library_api::copies::Copies<Sqlite> for crate::Library {
    #[inline]
    fn held(
        db: &Connection,
        view: &View,
        principal: &str,
        work: &str,
        silent: &[String],
    ) -> rusqlite::Result<Vec<Held>> {
        super::held(db, view, principal, work, silent)
    }

    #[inline]
    fn several(db: &Connection, work: &str, principal: &str) -> rusqlite::Result<bool> {
        super::several(db, work, principal)
    }

    #[inline]
    fn last_read(db: &Connection, principal: &str, work: &str) -> rusqlite::Result<Vec<String>> {
        super::last_read(db, principal, work)
    }

    #[inline]
    fn gone(db: &Connection, principal: &str) -> rusqlite::Result<Vec<Gone>> {
        super::gone(db, principal)
    }
    #[inline]
    fn candidates(db: &Connection, work: &str, principal: &str, edition: Option<&str>) -> rusqlite::Result<Vec<Copy>> {
        super::candidates(db, work, principal, edition)
    }
    #[inline]
    fn of(db: &Connection, connection: &str, work: &str) -> rusqlite::Result<Option<Copy>> {
        super::of(db, connection, work)
    }

    #[inline]
    fn private(db: &Connection, work: &str) -> rusqlite::Result<bool> {
        crate::works::private(db, &crate::works::canonical(db, work)?)
    }

    #[inline]
    fn all(db: &Connection, connection: &str) -> rusqlite::Result<Vec<Copy>> {
        super::all(db, connection)
    }

    #[inline]
    fn listed(db: &Connection, connection: &str, chapter: &str) -> rusqlite::Result<Option<(String, String)>> {
        super::listed(db, connection, chapter)
    }

    #[inline]
    fn open_to_all(db: &Connection, book: &str) -> rusqlite::Result<Option<String>> {
        super::open_to_all(db, book)
    }

    #[inline]
    fn added(db: &Connection, book: &str) -> rusqlite::Result<Option<(String, bool)>> {
        super::added(db, book)
    }

    #[inline]
    fn open_to_sources(db: &Connection, connection: &str, chapter: &str) -> rusqlite::Result<bool> {
        super::open_to_sources(db, connection, chapter)
    }

    #[inline]
    fn alone(db: &Connection, connection: &str, chapter: &str) -> rusqlite::Result<bool> {
        super::alone(db, connection, chapter)
    }

    #[inline]
    fn first_of(db: &Connection, connection: &str, series: &str) -> rusqlite::Result<Option<Copy>> {
        super::first_of(db, connection, series)
    }

    #[inline]
    fn find_or_create(
        db: &Connection,
        connection: &str,
        series: &str,
        chapter: &str,
        now: i64,
        identified: impl FnOnce() -> rusqlite::Result<Option<String>>,
    ) -> Result<Copy> {
        super::find_or_create(db, connection, series, chapter, now, identified)
    }
}
