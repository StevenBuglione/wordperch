use super::{Bookmark, Connection, Input, Result};
use wordperch_store::Sqlite;

impl wordperch_library_api::bookmarks::Bookmarks<Sqlite> for crate::Library {
    #[inline]
    fn validate(input: &Input) -> Result<()> {
        super::validate(input)
    }

    #[inline]
    fn scan_page(href: &str) -> bool {
        super::scan_page(href)
    }

    #[inline]
    fn for_book(db: &Connection, principal: &str, book: &str) -> rusqlite::Result<Vec<Bookmark>> {
        super::for_book(db, principal, book)
    }

    #[inline]
    fn insert(
        db: &Connection,
        principal: &str,
        book: &str,
        edition: &str,
        input: &Input,
        chapter: Option<i32>,
        now: i64,
    ) -> Result<Bookmark> {
        super::insert(db, principal, book, edition, input, chapter, now)
    }

    #[inline]
    fn delete(db: &Connection, principal: &str, id: &str) -> Result<()> {
        super::delete(db, principal, id)
    }
}
