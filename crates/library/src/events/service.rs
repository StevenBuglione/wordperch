use super::{Connection, Result};
use wordperch_store::Sqlite;

impl wordperch_library_api::events::Events<Sqlite> for crate::Library {
    #[inline]
    fn emit(
        db: &Connection,
        principal: &str,
        kind: &str,
        subject: &str,
        book: &str,
        data: &str,
        now: i64,
    ) -> Result<()> {
        super::emit(db, principal, kind, subject, book, data, now)
    }

    #[inline]
    fn private_book(db: &Connection, principal: &str, book: &str) -> rusqlite::Result<bool> {
        super::private_book(db, principal, book)
    }
}
