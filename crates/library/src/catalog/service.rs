use super::Connection;
use wordperch_store::Sqlite;

impl wordperch_library_api::catalog::Catalog<Sqlite> for crate::Library {
    #[inline]
    fn title(db: &Connection, book: &str) -> rusqlite::Result<String> {
        super::title(db, book)
    }

    #[inline]
    fn writers(db: &Connection, book: &str) -> rusqlite::Result<Vec<String>> {
        super::writers(db, book)
    }
}
