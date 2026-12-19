use super::{Connection, Matches, Result};
use wordperch_store::Sqlite;

impl wordperch_library_api::works::Works<Sqlite> for crate::Library {
    #[inline]
    fn matches(db: &Connection, names: &[(String, String)]) -> rusqlite::Result<Matches> {
        super::matches(db, names)
    }

    #[inline]
    fn split(db: &Connection, work: &str, copy: &str, now: i64) -> Result<String> {
        super::split(db, work, copy, now)
    }

    #[inline]
    fn decide_different(db: &Connection, a: &str, b: &str, now: i64) -> Result<()> {
        super::decide_different(db, a, b, now)
    }

    #[inline]
    fn reverse(db: &Connection, a: &str, b: &str) -> Result<()> {
        super::reverse(db, a, b)
    }
}
