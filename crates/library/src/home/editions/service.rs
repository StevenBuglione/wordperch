use super::{Connection, Date, DateDraft, Edition, OwnerDate, Result};
use wordperch_core::language::Language;
use wordperch_store::Sqlite;

impl wordperch_library_api::home::editions::Editions<Sqlite> for crate::Library {
    #[inline]
    fn today(now: i64) -> Date {
        super::today(now)
    }

    #[inline]
    fn add_date(db: &Connection, today: Date, draft: DateDraft<'_>, now: i64) -> Result<OwnerDate> {
        super::add_date(db, today, draft, now)
    }

    #[inline]
    fn change_date(db: &Connection, today: Date, id: &str, draft: DateDraft<'_>) -> Result<()> {
        super::change_date(db, today, id, draft)
    }

    #[inline]
    fn remove_date(db: &Connection, today: Date, id: &str) -> Result<()> {
        super::remove_date(db, today, id)
    }

    #[inline]
    fn kept(db: &Connection, day: Date) -> Result<Option<Edition>> {
        super::kept(db, day)
    }

    #[inline]
    fn for_day(db: &Connection, connection: &str, day: Date, now: i64) -> Result<Edition> {
        super::for_day(db, connection, day, now)
    }

    #[inline]
    fn said(db: &Connection, edition: Edition, language: Language) -> Result<Edition> {
        super::said(db, edition, language)
    }

    #[inline]
    fn run(db: &Connection, connection: &str, today: Date, now: i64) -> Result<()> {
        super::run(db, connection, today, now)
    }
}
