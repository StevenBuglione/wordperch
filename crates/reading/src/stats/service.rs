use super::{Connection, FinishChange, Goals, GoalsChange, Result, Stats, Visits, java};
use wordperch_reading_api::stats::Finish;
use wordperch_store::{CachedReads as _, Sqlite};

impl<L: wordperch_reading_api::library::Library<Sqlite>> wordperch_reading_api::stats::StatsCalls<Sqlite>
    for crate::Reading<L>
{
    #[inline]
    fn stats(db: &Connection, principal: &str, zone: &java::Zone, now_millis: i64) -> Result<Stats> {
        super::stats::<L>(db, principal, zone, now_millis)
    }

    #[inline]
    fn visits(db: &Connection, principal: &str, book: &str, now: i64) -> Result<Visits> {
        super::visits(db, principal, book, now)
    }

    #[inline]
    fn change_finish(db: &Connection, principal: &str, change: &FinishChange, now: i64) -> Result<Vec<i64>> {
        super::change_finish(db, principal, change, now)
    }

    #[inline]
    fn last_place(db: &Connection, principal: &str, book: &str) -> Result<Option<String>> {
        crate::again::last_place(db, principal, book)
    }

    #[inline]
    fn read_again(db: &Connection, principal: &str, book: &str, since: Finish<'_>) -> Result<bool> {
        crate::again::read_again(db, principal, book, since)
    }

    #[inline]
    fn read_since(db: &Connection, millis: i64) -> Result<bool> {
        Ok(db.query_row_cached(
            "SELECT EXISTS(SELECT 1 FROM reading_evidence_writer WHERE last_recorded_ms>=?)",
            [millis],
            |row| row.get(0),
        )?)
    }

    #[inline]
    fn set_goals(db: &Connection, principal: &str, change: &GoalsChange, now: i64) -> Result<Goals> {
        super::set_goals(db, principal, change, now)
    }
}
