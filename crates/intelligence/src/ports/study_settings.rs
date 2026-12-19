use crate::catalog::ModelOption;
use rusqlite::Connection;
use serde_json::Value;
use wordperch_intelligence_api::study::settings::Change;
use wordperch_store::Result;

impl wordperch_intelligence_api::study::settings::SettingsCalls<wordperch_store::Sqlite, crate::Intelligence>
    for crate::Intelligence
{
    #[inline]
    fn state<C: wordperch_intelligence_api::config::Config<wordperch_store::Sqlite>>(
        db: &Connection,
        reader: &str,
        display: bool,
        book: Option<&str>,
        models: &[ModelOption],
        now: i64,
    ) -> Result<Value> {
        crate::study::settings::state::<C>(db, reader, display, book, models, now)
    }
    #[inline]
    fn update(db: &Connection, reader: &str, change: &Change, models: &[ModelOption], now: i64) -> Result<()> {
        crate::study::settings::update(db, reader, change, models, now)
    }
}
