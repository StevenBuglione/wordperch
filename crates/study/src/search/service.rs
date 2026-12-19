use super::{Connection, NoteSearchHit, Result};
use wordperch_store::Sqlite;

impl wordperch_study_api::search::Search<Sqlite> for crate::Study {
    #[inline]
    fn search_notes(db: &Connection, principal: &str, query: &str) -> Result<Vec<NoteSearchHit>> {
        super::search_notes(db, principal, query)
    }
}
