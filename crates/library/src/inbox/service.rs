use super::{Connection, Post};
use wordperch_store::Sqlite;

impl wordperch_library_api::inbox::Inbox<Sqlite> for crate::Library {
    #[inline]
    fn post(db: &Connection, item: &Post<'_>, now: i64) -> wordperch_store::Result<()> {
        super::post(db, item, now)
    }

    #[inline]
    fn seen(db: &Connection, principal: &str, device: Option<&str>, now: i64) -> rusqlite::Result<()> {
        super::seen(db, principal, device, now)
    }
}
