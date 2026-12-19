use rusqlite::Connection;
use wordperch_store::Result;

impl wordperch_intelligence_api::assistant::history::HistoryCalls<wordperch_store::Sqlite, crate::Intelligence>
    for crate::Intelligence
{
    #[inline]
    fn clear_history(db: &Connection, principal: &str) -> Result<()> {
        crate::assistant::clear_history(db, principal)
    }
    #[inline]
    fn forget_operations(db: &Connection, principal: &str, operations: &[String]) -> Result<()> {
        crate::assistant::forget_operations(db, principal, operations)
    }
}
