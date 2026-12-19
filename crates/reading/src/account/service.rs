use super::{AiLog, Connection, Data, Preferences, Result};
use wordperch_store::Sqlite;

impl wordperch_reading_api::account::Account<Sqlite> for crate::Reading {
    #[inline]
    fn preferences(db: &Connection, principal: &str) -> rusqlite::Result<Preferences> {
        super::preferences(db, principal)
    }

    #[inline]
    fn change(db: &Connection, principal: &str, values: &[(String, String)], now: i64) -> Result<Preferences> {
        super::change(db, principal, values, now)
    }

    #[inline]
    fn prune(db: &Connection, principal: &str, now: i64) -> rusqlite::Result<()> {
        super::prune(db, principal, now)
    }

    #[inline]
    fn data(db: &Connection, principal: &str) -> rusqlite::Result<Data> {
        super::data(db, principal)
    }

    #[inline]
    fn ai_log(db: &Connection, principal: &str) -> rusqlite::Result<AiLog> {
        super::ai_log(db, principal)
    }
}
