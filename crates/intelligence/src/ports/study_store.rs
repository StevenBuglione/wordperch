use crate::rules::study::StudyHistory;
use crate::rules::study::StudyPage;
use crate::study::operations::Save;
use rusqlite::Connection;
use wordperch_intelligence_api::study::store::Kept;
use wordperch_store::Result;

impl wordperch_intelligence_api::study::store::StoreCalls<wordperch_store::Sqlite, crate::Intelligence>
    for crate::Intelligence
{
    #[inline]
    fn load(db: &Connection, reader: &str, book: &str, edition: &str) -> Result<StudyHistory> {
        crate::study::store::load(db, reader, book, edition)
    }
    #[inline]
    fn quiz_completed<C: wordperch_intelligence_api::config::Config<wordperch_store::Sqlite>>(
        db: &Connection,
        reader: &str,
        session: &str,
        book: &str,
        page: &StudyPage,
        now: i64,
    ) -> Result<()> {
        crate::study::store::quiz_completed::<C>(db, reader, session, book, page, now)
    }
    #[inline]
    fn save(db: &Connection, reader: &str, book: &str, edition: &str, history: &StudyHistory) -> Result<()> {
        crate::study::store::save(db, reader, book, edition, history)
    }
    #[inline]
    fn save_paragraph<C: wordperch_intelligence_api::config::Config<wordperch_store::Sqlite>>(
        db: &Connection,
        kept: &Kept<'_>,
        page: &StudyPage,
        selection: &Save,
        previous: Option<&str>,
        now: i64,
    ) -> Result<String> {
        crate::study::store::save_paragraph::<C>(db, kept, page, selection, previous, now)
    }
}
