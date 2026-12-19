use super::{Connection, Result};
use wordperch_store::Sqlite;

impl wordperch_study_api::Common<Sqlite> for crate::Study {
    #[inline]
    fn sweep(db: &Connection, now: i64) -> Result<()> {
        super::sweep(db, now)
    }
}
