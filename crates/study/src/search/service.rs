use super::{Connection, NoteSearchHit, Result};
use wordperch_store::Sqlite;

impl wordperch_study_api::search::Search<Sqlite> for crate::Study {
    #[inline]
    fn search_notes<R: wordperch_study_api::reading::Reading<Sqlite>>(
        db: &Connection,
        principal: &str,
        query: &str,
    ) -> Result<Vec<NoteSearchHit>> {
        super::search_notes::<R>(db, principal, query)
    }
}
