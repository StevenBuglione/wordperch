use super::{Ask, Row};
use wordperch_store::Sqlite;

impl wordperch_library_api::home::shelves::Shelves<Sqlite> for crate::Library {
    #[inline]
    fn curate(ask: &Ask<'_>) -> Vec<Row> {
        super::curate(ask)
    }
}
