use super::{Connection, Matches, Result};
use wordperch_store::Sqlite;

impl wordperch_library_api::works::Works<Sqlite> for crate::Library {
    #[inline]
    fn confirm(db: &Connection, a: &str, b: &str, now: i64) -> Result<()> {
        super::group::confirm(db, a, b, now)
    }
    #[inline]
    fn identify(db: &Connection, copy: &str, digest: &str, now: i64) -> Result<String> {
        super::group::identify(db, copy, digest, now)
    }
    #[inline]
    fn bind(db: &Connection, copy: &str, edition: &str) -> rusqlite::Result<()> {
        super::group::bind(db, copy, edition)
    }
    #[inline]
    fn settled(db: &Connection, copy: &str, digest: &str, edition: &str) -> Result<Option<String>> {
        super::group::settled(db, copy, digest, edition)
    }
    #[inline]
    fn canonical(db: &Connection, work: &str) -> rusqlite::Result<String> {
        super::canonical(db, work)
    }
    #[inline]
    fn matches(db: &Connection, names: &[(String, String)], gone: &str) -> rusqlite::Result<Matches> {
        super::matches(db, names, gone)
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
