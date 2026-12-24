use super::{AdminLibraries, Connection, Result};
use wordperch_store::Sqlite;

impl wordperch_library_api::members::Members<Sqlite> for crate::Library {
    #[inline]
    fn provider(db: &Connection, connection: &str) -> rusqlite::Result<Option<String>> {
        super::provider(db, connection)
    }
    #[inline]
    fn connect(
        db: &Connection,
        name: &str,
        location: &str,
        provider: &str,
        installation: Option<&str>,
        now: i64,
    ) -> Result<String> {
        super::connect(db, name, location, provider, installation, now)
    }
    #[inline]
    fn register(db: &Connection, name: &str, location: &str, provider: &str, now: i64) -> Result<String> {
        super::register(db, name, location, provider, now)
    }

    #[inline]
    fn libraries(db: &Connection, served: bool) -> rusqlite::Result<AdminLibraries> {
        super::libraries(db, served)
    }

    #[inline]
    fn names(db: &Connection) -> rusqlite::Result<Vec<(String, String)>> {
        super::names(db)
    }

    #[inline]
    fn order(db: &Connection, ids: &[String], now: i64) -> Result<()> {
        super::order(db, ids, now)
    }

    #[inline]
    fn change(db: &Connection, id: &str, enabled: Option<bool>, reader_accounts: Option<bool>, now: i64) -> Result<()> {
        super::change(db, id, enabled, reader_accounts, now)
    }

    #[inline]
    fn remove(db: &Connection, id: &str, now: i64) -> Result<()> {
        super::remove(db, id, now)
    }

    #[inline]
    fn drop_private(db: &Connection, id: &str) -> Result<()> {
        super::drop_private(db, id)
    }

    #[inline]
    fn unlink_account(db: &Connection, reader: &str, key: &str, now: i64) -> Result<()> {
        super::unlink_account(db, reader, key, now)
    }
}
