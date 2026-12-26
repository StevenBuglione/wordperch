use rusqlite::Connection;
use wordperch_intelligence_api::preferences::Stored;
use wordperch_store::Result;

impl wordperch_intelligence_api::preferences::PreferencesCalls<wordperch_store::Sqlite, crate::Intelligence>
    for crate::Intelligence
{
    #[inline]
    fn read(db: &Connection, reader: &str) -> Result<Stored> {
        crate::preferences::read(db, reader)
    }

    #[inline]
    fn stop_asking_about_chapters(db: &Connection, reader: &str) -> Result<()> {
        crate::preferences::stop_asking_about_chapters(db, reader)
    }
}
