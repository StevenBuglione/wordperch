use super::{Connection, Curator, Result};
use wordperch_store::Sqlite;

impl wordperch_study_api::grants::Grants<Sqlite> for crate::Study {
    #[inline]
    fn can_use(db: &Connection, principal: &str, profile: &str, scheduled: bool) -> Result<bool> {
        super::can_use(db, principal, profile, scheduled)
    }

    #[inline]
    fn curators(db: &Connection, source: &str) -> Result<Vec<Curator>> {
        super::curators(db, source)
    }

    #[inline]
    fn set_curator(db: &Connection, source: &str, principal: &str, curator: bool, now: i64) -> Result<Curator> {
        super::set_curator(db, source, principal, curator, now)
    }
}
