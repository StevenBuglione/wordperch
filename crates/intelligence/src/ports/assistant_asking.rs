use crate::rules::scope::Scope;
use rusqlite::Connection;
use wordperch_store::Result;

impl wordperch_intelligence_api::assistant::asking::AskingCalls<wordperch_store::Sqlite, crate::Intelligence>
    for crate::Intelligence
{
    #[inline]
    fn check_scope<C: wordperch_intelligence_api::config::Config<wordperch_store::Sqlite>>(
        db: &Connection,
        reader: &str,
        book: &str,
        edition: &str,
        expected: &Scope,
        note: Option<&str>,
    ) -> Result<()> {
        crate::assistant::check_scope::<C>(db, reader, book, edition, expected, note)
    }
    #[inline]
    fn record_ask<C: wordperch_intelligence_api::config::Config<wordperch_store::Sqlite>>(
        db: &Connection,
        reader: &str,
        book: &str,
        question: &str,
        up_to: Option<i32>,
        now: i64,
    ) -> Result<()> {
        crate::assistant::record_ask::<C>(db, reader, book, question, up_to, now)
    }
}
