use super::{Checked, Connection, Font, Fonts, Result};
use wordperch_store::Sqlite;

impl wordperch_library_api::fonts::FontsCalls<Sqlite> for crate::Library {
    #[inline]
    fn list(db: &Connection, principal: &str) -> rusqlite::Result<Fonts> {
        super::list(db, principal)
    }

    #[inline]
    fn data(db: &Connection, principal: &str, id: &str) -> Result<(Vec<u8>, String)> {
        super::data(db, principal, id)
    }

    #[inline]
    fn rename(db: &Connection, principal: &str, id: &str, family: &str) -> Result<Fonts> {
        super::rename(db, principal, id, family)
    }

    #[inline]
    fn add(db: &Connection, principal: &str, file_name: &str, font: &Checked, now: i64) -> Result<Font> {
        super::add(db, principal, file_name, font, now)
    }

    #[inline]
    fn remove(db: &Connection, principal: &str, id: &str) -> Result<()> {
        super::remove(db, principal, id)
    }
}
