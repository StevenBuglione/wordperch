use super::{AgeLimit, BookListing, Connection, Finish, Result, SeriesListing, SyncState};
use wordperch_store::Sqlite;

impl wordperch_library_api::catalog::sync::Sync<Sqlite> for crate::Library {
    #[inline]
    fn state(db: &Connection, principal: &str, connection: &str) -> rusqlite::Result<Option<SyncState>> {
        super::state(db, principal, connection)
    }

    #[inline]
    fn libraries(db: &Connection, principal: &str, connection: &str) -> rusqlite::Result<Option<Vec<String>>> {
        super::libraries(db, principal, connection)
    }

    #[inline]
    fn last_libraries(db: &Connection, principal: &str, connection: &str) -> rusqlite::Result<Option<Vec<String>>> {
        super::last_libraries(db, principal, connection)
    }

    #[inline]
    fn ready(db: &Connection, principal: &str, connection: &str) -> rusqlite::Result<bool> {
        super::ready(db, principal, connection)
    }

    #[inline]
    fn browsable(
        db: &Connection,
        principal: &str,
        connection: &str,
        limit: Option<AgeLimit>,
    ) -> rusqlite::Result<bool> {
        super::browsable(db, principal, connection, limit)
    }

    #[inline]
    fn listed(
        db: &Connection,
        principal: &str,
        connection: &str,
        series: &[SeriesListing],
        limit: Option<AgeLimit>,
    ) -> rusqlite::Result<()> {
        super::listed::listed(db, principal, connection, series, limit)
    }

    #[inline]
    fn outdated(db: &Connection, connection: &str) -> rusqlite::Result<bool> {
        super::outdated(db, connection)
    }

    #[inline]
    fn fill_isbn13(db: &Connection, connection: &str) -> rusqlite::Result<usize> {
        super::fill_isbn13(db, connection)
    }

    #[inline]
    fn begin(db: &Connection, principal: &str, connection: &str, now: i64) -> rusqlite::Result<()> {
        super::begin(db, principal, connection, now)
    }

    #[inline]
    fn stopped(db: &Connection, principal: &str, connection: &str, reason: &str) -> rusqlite::Result<()> {
        super::stopped(db, principal, connection, reason)
    }

    #[inline]
    fn store_listed(
        db: &Connection,
        principal: &str,
        connection: &str,
        listed: &[SeriesListing],
        generation: i64,
    ) -> Result<Vec<String>> {
        super::store_listed(db, principal, connection, listed, generation)
    }

    #[inline]
    fn totals(db: &Connection, principal: &str, connection: &str, total: usize, done: usize) -> rusqlite::Result<()> {
        super::totals(db, principal, connection, total, done)
    }

    #[inline]
    fn done(db: &Connection, principal: &str, connection: &str, done: usize) -> rusqlite::Result<()> {
        super::done(db, principal, connection, done)
    }

    #[inline]
    fn finish(db: &Connection, sync: Finish<'_>, now: i64) -> rusqlite::Result<()> {
        super::finish(db, sync, now)
    }

    #[inline]
    fn store_books(
        db: &Connection,
        principal: &str,
        connection: &str,
        listing: &SeriesListing,
        books: &[BookListing],
        now: i64,
    ) -> Result<()> {
        super::store_books(db, principal, connection, listing, books, now)
    }
}
