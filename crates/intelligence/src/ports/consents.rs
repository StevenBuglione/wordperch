use rusqlite::Connection;
use wordperch_core::language::Language;
use wordperch_intelligence_api::consents::Change;
use wordperch_intelligence_api::consents::Consent;
use wordperch_intelligence_api::consents::Terms;
use wordperch_store::Result;

impl wordperch_intelligence_api::consents::ConsentsCalls<wordperch_store::Sqlite, crate::Intelligence>
    for crate::Intelligence
{
    #[inline]
    fn accept(db: &Connection, reader: &str, provider: &str, change: &Change, now: i64) -> Result<Consent> {
        crate::consents::accept(db, reader, provider, change, now)
    }
    #[inline]
    fn terms(db: &Connection, reader: &str, provider: &str, language: Language) -> Result<Terms> {
        crate::consents::terms(db, reader, provider, language)
    }
    #[inline]
    fn withdraw(db: &Connection, reader: &str, provider: &str) -> Result<()> {
        crate::consents::withdraw(db, reader, provider)
    }
}
