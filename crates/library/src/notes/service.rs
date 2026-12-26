use super::{Connection, Draft, Input, Note, Noted, Place, ReaderEdition, Result, Review, Revisions};
use wordperch_store::Sqlite;

impl wordperch_library_api::notes::Notes<Sqlite> for crate::Library {
    #[inline]
    fn one(db: &Connection, principal: &str, id: &str) -> rusqlite::Result<Option<(Note, String)>> {
        super::one(db, principal, id)
    }

    #[inline]
    fn noted_books(db: &Connection, principal: &str) -> rusqlite::Result<Vec<Noted>> {
        super::noted_books(db, principal)
    }

    #[inline]
    fn for_book(db: &Connection, principal: &str, book: &str) -> rusqlite::Result<Vec<Note>> {
        super::for_book(db, principal, book)
    }

    #[inline]
    fn change(db: &Connection, principal: &str, id: &str, body: &str, now: i64, expected: Option<i32>) -> Result<Note> {
        super::change(db, principal, id, body, now, expected)
    }

    #[inline]
    fn delete(db: &Connection, principal: &str, id: &str, expected: Option<i32>) -> Result<()> {
        super::delete(db, principal, id, expected)
    }

    #[inline]
    fn discard_draft(db: &Connection, principal: &str, id: &str) -> rusqlite::Result<()> {
        super::discard_draft(db, principal, id)
    }

    #[inline]
    fn revisions(db: &Connection, principal: &str, id: &str) -> Result<Revisions> {
        super::revisions(db, principal, id)
    }

    #[inline]
    fn restore(db: &Connection, principal: &str, id: &str, revision: i32, expected: i32, now: i64) -> Result<Note> {
        super::restore(db, principal, id, revision, expected, now)
    }

    #[inline]
    fn book_of(db: &Connection, note: &str) -> Result<String> {
        super::book_of(db, note)
    }

    #[inline]
    fn chapter(db: &Connection, edition: &str, href: &str) -> rusqlite::Result<Option<i32>> {
        super::chapter(db, edition, href)
    }

    #[inline]
    fn place(db: &Connection, principal: &str, note: &str, edition: &str, spot: &Place, now: i64) -> Result<Note> {
        super::place(db, principal, note, edition, spot, now)
    }

    #[inline]
    fn leave(db: &Connection, principal: &str, note: &str) -> Result<()> {
        super::leave(db, principal, note)
    }

    #[inline]
    fn drafts(db: &Connection, principal: &str) -> rusqlite::Result<Vec<Draft>> {
        super::drafts(db, principal)
    }

    #[inline]
    fn draft_book(db: &Connection, principal: &str, id: &str) -> rusqlite::Result<Option<String>> {
        super::draft_book(db, principal, id)
    }

    #[inline]
    fn validate(input: &Input) -> Result<()> {
        super::validate(input)
    }

    #[inline]
    fn section_length(db: &Connection, edition: &str, href: &str) -> rusqlite::Result<Option<usize>> {
        super::section_length(db, edition, href)
    }

    #[inline]
    fn edition_for(db: &Connection, principal: &str, book: &str) -> rusqlite::Result<Option<String>> {
        super::edition_for(db, principal, book)
    }

    #[inline]
    fn insert(db: &Connection, principal: &str, book: &str, edition: &str, input: &Input, now: i64) -> Result<Note> {
        super::insert(db, principal, book, edition, input, now)
    }

    #[inline]
    fn insert_quietly(
        db: &Connection,
        principal: &str,
        book: &str,
        edition: &str,
        input: &Input,
        now: i64,
    ) -> Result<Note> {
        super::insert_quietly(db, principal, book, edition, input, now)
    }

    #[inline]
    fn save_draft(
        db: &Connection,
        at: ReaderEdition<'_>,
        input: &Input,
        device: Option<&str>,
        now: i64,
    ) -> Result<Draft> {
        super::save_draft(db, at, input, device, now)
    }

    #[inline]
    fn reviews(db: &Connection, principal: &str, book: &str, edition: &str) -> rusqlite::Result<Vec<Review>> {
        super::reviews(db, principal, book, edition)
    }
}
