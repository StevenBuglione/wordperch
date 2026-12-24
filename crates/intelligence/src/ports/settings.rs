use rusqlite::Connection;
use rusqlite::Transaction;
use wordperch_intelligence_api::settings::Body;
use wordperch_intelligence_api::settings::Change;
use wordperch_intelligence_api::settings::Providers;
use wordperch_intelligence_api::settings::ReaderOpenCode;
use wordperch_store::Result;

impl wordperch_intelligence_api::settings::SettingsCalls<wordperch_store::Sqlite, crate::Intelligence>
    for crate::Intelligence
{
    #[inline]
    fn claude_readers(db: &Connection) -> Result<bool> {
        crate::settings::claude_readers(db)
    }
    #[inline]
    fn codex_voice(db: &Connection) -> Result<Option<String>> {
        crate::settings::codex_voice(db)
    }
    #[inline]
    fn codex_operator(db: &Connection) -> Result<Option<String>> {
        crate::settings::codex_operator(db)
    }
    #[inline]
    fn read(db: &Connection, providers: &Providers) -> Result<Body> {
        crate::settings::read(db, providers)
    }
    #[inline]
    fn chosen_providers(db: &Connection) -> Result<Vec<String>> {
        crate::settings::chosen_providers(db)
    }
    #[inline]
    fn reader_open_code(db: &Connection) -> Result<ReaderOpenCode> {
        crate::settings::reader_open_code(db)
    }
    #[inline]
    fn write<C: wordperch_intelligence_api::config::Config<wordperch_store::Sqlite>>(
        tx: &Transaction<'_>,
        change: &Change,
        reader: Option<&str>,
        now: i64,
    ) -> Result<bool> {
        crate::settings::write::<C>(tx, change, reader, now)
    }
}
