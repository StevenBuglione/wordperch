use super::{Author, Connection, View};
use wordperch_store::Sqlite;

impl wordperch_library_api::catalog::search::Search<Sqlite> for crate::Library {
    #[inline]
    fn view_authors_matching(this: &View, db: &Connection, text: &str) -> rusqlite::Result<Vec<Author>> {
        super::view_authors_matching(this, db, text)
    }

    #[inline]
    fn view_names(this: &View, db: &Connection) -> rusqlite::Result<Vec<String>> {
        super::view_names(this, db)
    }

    #[inline]
    fn nearest_spelling(query: &str, names: &[String]) -> Option<String> {
        super::nearest_spelling(query, names)
    }
}
