use super::{Carried, Connection, Contents, Result};
use wordperch_store::Sqlite;

impl<L: wordperch_reading_api::library::Library<Sqlite>> wordperch_reading_api::prepared::Prepared<Sqlite>
    for crate::Reading<L>
{
    #[inline]
    fn prepared_from(db: &Connection, book: &str, digest: &str) -> Result<Option<(String, String)>> {
        super::prepared_from(db, book, digest)
    }

    #[inline]
    fn store(
        db: &Connection,
        id: &str,
        book: &str,
        digest: &str,
        version: &str,
        contents: &Contents<'_>,
    ) -> Result<String> {
        super::store(db, id, book, digest, version, contents)
    }

    #[inline]
    fn has_pages(db: &Connection, edition: &str) -> Result<bool> {
        super::has_pages(db, edition)
    }

    #[inline]
    fn keep_pages(db: &Connection, edition: &str, starts: &[(String, usize)]) -> Result<()> {
        super::keep_pages(db, edition, starts)
    }

    #[inline]
    fn carry_over(db: &Connection, principal: &str, book: &str, edition: &str, now: i64, opening: bool) -> Result<i32> {
        super::carry_over::<L>(db, principal, book, edition, now, opening)
    }

    #[inline]
    fn carry_places(db: &Connection, principal: &str, book: &str, edition: &str) -> Result<Carried> {
        super::carry_places::<L>(db, principal, book, edition)
    }

    #[inline]
    fn settled(db: &Connection, principal: &str, book: &str, edition: &str) -> Result<bool> {
        super::settled(db, principal, book, edition)
    }

    #[inline]
    fn opened_again(db: &Connection, principal: &str, book: &str, edition: &str, now: i64) -> Result<()> {
        super::opened_again(db, principal, book, edition, now)
    }
}
