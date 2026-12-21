use super::{Connection, Copy, Result};
use wordperch_store::Sqlite;

impl wordperch_library_api::copies::Copies<Sqlite> for crate::Library {
    #[inline]
    fn candidates(db: &Connection, work: &str, principal: &str, edition: Option<&str>) -> rusqlite::Result<Vec<Copy>> {
        super::candidates(db, work, principal, edition)
    }
    #[inline]
    fn of(db: &Connection, connection: &str, work: &str) -> rusqlite::Result<Option<Copy>> {
        super::of(db, connection, work)
    }

    #[inline]
    fn all(db: &Connection, connection: &str) -> rusqlite::Result<Vec<Copy>> {
        super::all(db, connection)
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
