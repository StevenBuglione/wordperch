use super::{Connection, Entry, Grade, Result, Review};
use wordperch_store::Sqlite;

impl wordperch_library_api::notebook::Notebook<Sqlite> for crate::Library {
    #[inline]
    fn grade(db: &Connection, principal: &str, input: &Grade, now: i64) -> Result<Review> {
        super::grade(db, principal, input, now)
    }

    #[inline]
    fn forms() -> serde_json::Value {
        super::forms()
    }

    #[inline]
    fn entries(db: &Connection, principal: &str, limit: i64, before: i64, after: &str, now: i64) -> Result<Vec<Entry>> {
        super::entries(db, principal, limit, before, after, now)
    }

    #[inline]
    fn brief(db: &Connection, principal: &str, limit: i64) -> Result<Vec<Entry>> {
        super::brief(db, principal, limit)
    }
}
