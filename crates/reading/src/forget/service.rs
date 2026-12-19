use super::{Connection, Result};
use wordperch_store::Sqlite;

impl wordperch_reading_api::forget::Forget<Sqlite> for crate::Reading {
    #[inline]
    fn forget_book(db: &Connection, principal: &str, book: &str) -> Result<()> {
        super::forget_book(db, principal, book)
    }

    #[inline]
    fn delete_profile(db: &Connection, principal: &str) -> Result<()> {
        super::delete_profile(db, principal)
    }
}
