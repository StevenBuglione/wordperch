use super::{Accept, Accepted, Connection, HashSet, Result, Suggestion};
use wordperch_core::language::Language;
use wordperch_store::Sqlite;

impl wordperch_library_api::suggestions::Suggestions<Sqlite> for crate::Library {
    #[inline]
    fn noted_books(db: &Connection, principal: &str) -> rusqlite::Result<Vec<String>> {
        super::noted_books(db, principal)
    }

    #[inline]
    fn list<S: std::hash::BuildHasher>(
        db: &Connection,
        principal: &str,
        books: Option<&HashSet<String, S>>,
        now: i64,
        language: Language,
    ) -> Result<Vec<Suggestion>> {
        super::list::<S>(db, principal, books, now, language)
    }

    #[inline]
    fn skip(db: &Connection, principal: &str, id: &str, now: i64) -> Result<()> {
        super::skip(db, principal, id, now)
    }

    #[inline]
    fn forget_book_results(db: &Connection, principal: &str, book: &str) -> Result<()> {
        super::forget_book_results(db, principal, book)
    }

    #[inline]
    fn accept(db: &Connection, principal: &str, request: &Accept, now: i64) -> Result<Accepted> {
        super::accept(db, principal, request, now)
    }
}
