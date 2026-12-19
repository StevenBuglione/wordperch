use super::{Connection, Input, Item, List, Result};
use wordperch_store::Sqlite;

impl wordperch_reading_api::feedback::Feedback<Sqlite> for crate::Reading {
    #[inline]
    fn list(db: &Connection) -> rusqlite::Result<List> {
        super::list(db)
    }

    #[inline]
    fn mark(db: &Connection, id: &str, state: &str, now: i64) -> Result<()> {
        super::mark(db, id, state, now)
    }

    #[inline]
    fn reply(db: &Connection, id: &str, reply: &str, up_to: Option<i32>, now: i64) -> Result<()> {
        super::reply(db, id, reply, up_to, now)
    }

    #[inline]
    fn send(db: &Connection, principal: &str, reader: &str, input: &Input, now: i64) -> Result<Item> {
        super::send(db, principal, reader, input, now)
    }
}
