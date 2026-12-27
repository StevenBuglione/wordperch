use super::{Change, Connection, Date, Home, Result};
use wordperch_core::language::Language;
use wordperch_store::Sqlite;

impl wordperch_library_api::home::admin::Admin<Sqlite> for crate::Library {
    #[inline]
    fn view(db: &Connection, connection: &str, today: Date, now: i64, language: Language) -> Result<Home> {
        super::view(db, connection, today, now, language)
    }

    #[inline]
    fn change(db: &Connection, connection: &str, today: Date, change: &Change, now: i64) -> Result<()> {
        super::change(db, connection, today, change, now)
    }
}
