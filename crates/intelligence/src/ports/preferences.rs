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
}
