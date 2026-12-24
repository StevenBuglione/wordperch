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
    fn near<C: wordperch_intelligence_api::config::Config<wordperch_store::Sqlite>>(
        db: &Connection,
        edition: &str,
        href: &str,
        offset: i32,
        scope: &wordperch_intelligence_api::rules::scope::Scope,
    ) -> Result<Option<wordperch_intelligence_api::rules::brief::Near>> {
        crate::voice::near::<C>(db, edition, href, offset, scope)
    }

    #[inline]
    fn ahead<C: wordperch_intelligence_api::config::Config<wordperch_store::Sqlite>>(
        db: &Connection,
        reader: &str,
        edition: &str,
    ) -> Result<wordperch_intelligence_api::voice::session::Ahead> {
        crate::voice::ahead::<C>(db, reader, edition)
    }

    #[inline]
    fn sketches(
        loads: wordperch_intelligence_api::voice::pictures::Loads,
    ) -> std::sync::Arc<dyn wordperch_intelligence_api::voice::pictures::Sketches> {
        crate::voice::sketches(loads)
    }

    #[inline]
    fn receipt(
        db: &Connection,
        reader: &str,
        id: &str,
        now: i64,
    ) -> Result<wordperch_intelligence_api::voice::Receipt> {
        crate::voice::receipts::find(db, reader, id, now)
    }

    #[inline]
    fn undo<C: wordperch_intelligence_api::config::Config<wordperch_store::Sqlite>>(
        db: &Connection,
        reader: &str,
        id: &str,
        now: i64,
    ) -> Result<wordperch_intelligence_api::voice::Receipt> {
        crate::voice::receipts::undo::<C>(db, reader, id, now)
    }
}
