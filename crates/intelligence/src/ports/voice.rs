use rusqlite::Connection;
use wordperch_store::Result;

impl wordperch_intelligence_api::voice::VoiceCalls<wordperch_store::Sqlite, crate::Intelligence>
    for crate::Intelligence
{
    #[inline]
    fn passage<C: wordperch_intelligence_api::config::Config<wordperch_store::Sqlite>>(
        db: &Connection,
        reader: &str,
        book: &str,
        href: &str,
        offset: i32,
    ) -> Result<String> {
        crate::voice::passage::<C>(db, reader, book, href, offset)
    }
    #[inline]
    fn refusal(db: &Connection, reader: &str) -> Result<Option<(&'static str, &'static str)>> {
        crate::voice::refusal(db, reader)
    }
}
