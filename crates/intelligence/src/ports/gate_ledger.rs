use crate::gate::Choice;
use crate::gate::Usage;
use crate::tasks::model::TaskKind;
use rusqlite::Connection;
use wordperch_store::Result;

impl wordperch_intelligence_api::gate::ledger::LedgerCalls<wordperch_store::Sqlite, crate::Intelligence>
    for crate::Intelligence
{
    #[inline]
    fn check(db: &Connection, reader: &str, book: Option<&str>, choice: &Choice) -> Result<()> {
        crate::gate::check(db, reader, book, choice)
    }
    #[inline]
    fn consent_required(provider: &str) -> bool {
        crate::gate::consent_required(provider)
    }
    #[inline]
    fn expire_receipts(db: &Connection, now: i64) -> Result<()> {
        crate::gate::expire_receipts(db, now)
    }
    #[inline]
    fn kind(task: &str, compares: bool) -> TaskKind {
        crate::gate::kind(task, compares)
    }
    #[inline]
    fn privacy(db: &Connection, reader: &str, book: Option<&str>) -> Result<(i64, bool)> {
        crate::gate::privacy(db, reader, book)
    }
    #[inline]
    fn quote(
        db: &Connection,
        reader: &str,
        provider: &str,
        task: &str,
        since: i64,
        compares: &str,
    ) -> Result<crate::study::operations::StudyCost> {
        crate::gate::quote(db, reader, provider, task, since, compares)
    }
    #[inline]
    fn report(db: &Connection, reader: &str, id: &str, end: Option<(&str, i64)>, usage: &Usage) -> Result<bool> {
        crate::gate::report(db, reader, id, end, usage)
    }
    #[inline]
    fn settle(db: &Connection, reader: &str, id: &str, state: &str, now: i64) -> Result<bool> {
        crate::gate::settle(db, reader, id, state, now)
    }
}
