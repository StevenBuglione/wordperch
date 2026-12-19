use super::{Connection, Result, Summary};
use wordperch_store::Sqlite;
use wordperch_study_api::bundle::Import;

impl wordperch_study_api::bundle::Bundle<Sqlite> for crate::Study {
    #[inline]
    fn import(db: &Connection, principal: &str, zip: &[u8], import: Import<'_>, now: i64) -> Result<Summary> {
        super::import(
            db,
            principal,
            zip,
            import.audience,
            import.dry_run,
            import.operation,
            now,
        )
    }
}
