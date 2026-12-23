use rusqlite::Connection;
use wordperch_reading_api::music::{BookMusic, Choice, Chosen, Part};
use wordperch_store::{Result, Sqlite};

impl<L: wordperch_reading_api::library::Library<Sqlite>> BookMusic<Sqlite> for crate::Reading<L> {
    #[inline]
    fn chosen(db: &Connection, principal: &str, book: &str, edition: Option<&str>) -> Result<Chosen> {
        super::chosen(db, principal, book, edition)
    }

    #[inline]
    fn choose(
        db: &Connection,
        principal: &str,
        book: &str,
        part: Part<'_>,
        choice: Option<&Choice>,
        now: i64,
    ) -> Result<()> {
        super::choose(db, principal, book, part, choice, now)
    }

    #[inline]
    fn switch(db: &Connection, principal: &str, book: &str, on: bool, now: i64) -> Result<()> {
        super::switch(db, principal, book, on, now)
    }
}
