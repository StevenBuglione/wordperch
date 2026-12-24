use super::{Connection, CoverState, Due, HashMap, Seen, View};
use wordperch_store::Sqlite;

impl wordperch_library_api::cover_checks::CoverChecks<Sqlite> for crate::Library {
    #[inline]
    fn due(db: &Connection, view: &View, after: Option<&str>, limit: usize, now: i64) -> rusqlite::Result<Vec<Due>> {
        super::due(db, view, after, limit, now)
    }

    #[inline]
    fn due_count(db: &Connection, view: &View, now: i64) -> rusqlite::Result<usize> {
        super::due_count(db, view, now)
    }

    #[inline]
    fn ever_seen(db: &Connection, view: &View) -> rusqlite::Result<bool> {
        super::ever_seen(db, view)
    }

    #[inline]
    fn keep(db: &Connection, book: &Due, seen: Option<&Seen>, now: i64) -> rusqlite::Result<()> {
        super::keep(db, book, seen, now)
    }

    #[inline]
    fn replaced_file(db: &Connection, copy: &str, digest: &[u8]) -> rusqlite::Result<Option<Due>> {
        super::replaced_file(db, copy, digest)
    }

    #[inline]
    fn find_borrowed(db: &Connection) -> rusqlite::Result<usize> {
        super::find_borrowed(db)
    }

    #[inline]
    fn cover_states(db: &Connection, principal: &str, books: &[&str]) -> rusqlite::Result<HashMap<String, CoverState>> {
        super::cover_states(db, principal, books)
    }

    #[inline]
    fn choose_cover(db: &Connection, principal: &str, book: &str, original: bool, now: i64) -> rusqlite::Result<()> {
        super::choose_cover(db, principal, book, original, now)
    }
}
