use super::{Connection, HashMap, Position, Summary};
use wordperch_store::Sqlite;

impl wordperch_library_api::home::cinema::Cinema<Sqlite> for crate::Library {
    #[inline]
    fn position(db: &Connection, edition: &str, href: Option<&str>, offset: i32) -> rusqlite::Result<Position> {
        super::position(db, edition, href, offset)
    }

    #[inline]
    fn summaries(db: &Connection, principal: &str, books: &[String]) -> rusqlite::Result<HashMap<String, Summary>> {
        super::summaries(db, principal, books)
    }

    #[inline]
    fn passage_at(db: &Connection, edition: &str, href: &str, offset: i32) -> rusqlite::Result<Option<String>> {
        super::passage_at(db, edition, href, offset)
    }

    #[inline]
    fn clip(text: &str, max: usize) -> String {
        super::clip(text, max)
    }
}
