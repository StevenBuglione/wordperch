use super::{Connection, Event, Result};
use wordperch_store::Sqlite;

impl wordperch_library_api::events::Events<Sqlite> for crate::Library {
    #[inline]
    fn emit(db: &Connection, event: Event<'_>, now: i64) -> Result<()> {
        super::emit(db, event, now)
    }

    #[inline]
    fn private_book(db: &Connection, principal: &str, book: &str) -> rusqlite::Result<bool> {
        super::private_book(db, principal, book)
    }

    #[inline]
    fn ids_of_book(db: &Connection, book: &str) -> rusqlite::Result<Vec<String>> {
        super::ids_of_book(db, book)
    }

    #[inline]
    fn private_books(db: &Connection, principal: &str) -> rusqlite::Result<Vec<String>> {
        super::private_books(db, principal)
    }
}
