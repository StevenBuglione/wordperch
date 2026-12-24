use super::{Connection, Result};
use wordperch_store::Sqlite;

impl<L: wordperch_reading_api::library::Library<Sqlite>> wordperch_reading_api::forget::Forget<Sqlite>
    for crate::Reading<L>
{
    #[inline]
    fn forget_book(db: &Connection, principal: &str, book: &str) -> Result<()> {
        super::forget_book::<L>(db, principal, book)
    }

    #[inline]
    fn forget_text(db: &Connection, book: &str) -> Result<()> {
        super::forget_text(db, book)
    }

    #[inline]
    fn let_text_go(db: &Connection, digest: &str) -> Result<()> {
        super::let_text_go(db, digest)
    }

    #[inline]
    fn delete_profile(db: &Connection, principal: &str) -> Result<()> {
        super::delete_profile(db, principal)
    }
}
