use super::{Connection, Edit, Export, Field, Projection, Result};
use wordperch_store::Sqlite;

impl wordperch_study_api::enrichments::Enrichments<Sqlite> for crate::Study {
    #[inline]
    fn read<R: wordperch_study_api::reading::Reading<Sqlite>>(
        db: &Connection,
        principal: &str,
        edition: &str,
        reveal_all: bool,
    ) -> Result<Projection> {
        super::read::<R>(db, principal, edition, reveal_all)
    }

    #[inline]
    fn edit(db: &Connection, principal: &str, edition: &str, key: &str, edit: &Edit, now: i64) -> Result<Field> {
        super::edit(db, principal, edition, key, edit, now)
    }

    #[inline]
    fn export<R: wordperch_study_api::reading::Reading<Sqlite>>(
        db: &Connection,
        principal: &str,
        request: &Export,
    ) -> Result<Vec<u8>> {
        super::export::<R>(db, principal, request)
    }
}
