use rusqlite::Connection;
use wordperch_intelligence_api::usage::Privacy;
use wordperch_intelligence_api::usage::ReaderUsage;
use wordperch_intelligence_api::usage::Receipt;
use wordperch_intelligence_api::usage::Summary;
use wordperch_store::Result;

impl wordperch_intelligence_api::usage::UsageCalls<wordperch_store::Sqlite, crate::Intelligence>
    for crate::Intelligence
{
    #[inline]
    fn find(db: &Connection, reader: &str, id: &str) -> Result<Option<Receipt>> {
        crate::usage::find(db, reader, id)
    }
    #[inline]
    fn readers<C: wordperch_intelligence_api::config::Config<wordperch_store::Sqlite>>(
        db: &Connection,
        now: i64,
    ) -> Result<Vec<ReaderUsage>> {
        crate::usage::readers::<C>(db, now)
    }
    #[inline]
    fn reconcilable(db: &Connection, reader: &str, id: &str) -> Result<Option<(String, String)>> {
        crate::usage::reconcilable(db, reader, id)
    }
    #[inline]
    fn resolve(db: &Connection, reader: &str, id: &str, not_charged: bool) -> Result<Receipt> {
        crate::usage::resolve(db, reader, id, not_charged)
    }
    #[inline]
    fn set_privacy(db: &Connection, reader: &str, book: &str, change: &Privacy) -> Result<Privacy> {
        crate::usage::set_privacy(db, reader, book, change)
    }
    #[inline]
    fn summary<C: wordperch_intelligence_api::config::Config<wordperch_store::Sqlite>>(
        db: &Connection,
        reader: &str,
        now: i64,
    ) -> Result<Summary> {
        crate::usage::summary::<C>(db, reader, now)
    }
    #[inline]
    fn usage(db: &Connection, reader: &str, now: i64) -> Result<Vec<Receipt>> {
        crate::usage::usage(db, reader, now)
    }
}
