use super::{Card, Connection, Entry, Grade, Note, NoteText, Noted, Result, Review, Span, Within};
use wordperch_store::Sqlite;

impl wordperch_library_api::notebook::Notebook<Sqlite> for crate::Library {
    #[inline]
    fn notes_in_order(db: &Connection, principal: &str, book: &str) -> Result<Vec<NoteText>> {
        super::notes_in_order(db, principal, book)
    }

    #[inline]
    fn note_counts(db: &Connection, principal: &str, book: &str) -> Result<Vec<(String, i32)>> {
        super::note_counts(db, principal, book)
    }

    #[inline]
    fn recent_notes(db: &Connection, principal: &str, limit: i32) -> Result<Vec<Note>> {
        super::recent_notes(db, principal, limit)
    }

    #[inline]
    fn cards(db: &Connection, principal: &str, due: bool, limit: i32, now: i64) -> Result<Vec<Card>> {
        super::cards(db, principal, due, limit, now)
    }

    #[inline]
    fn cards_due(db: &Connection, principal: &str, now: i64, within: Within<'_>) -> Result<i64> {
        super::cards_due(db, principal, now, within)
    }

    #[inline]
    fn notes_due(db: &Connection, principal: &str, book: &str, now: i64) -> Result<Vec<String>> {
        super::notes_due(db, principal, book, now)
    }

    #[inline]
    fn book_of_review(db: &Connection, principal: &str, review: &str) -> Result<Option<String>> {
        super::book_of_review(db, principal, review)
    }

    #[inline]
    fn grade(db: &Connection, principal: &str, input: &Grade, now: i64) -> Result<Review> {
        super::grade(db, principal, input, now)
    }

    #[inline]
    fn forms() -> serde_json::Value {
        super::forms()
    }

    #[inline]
    fn entries(db: &Connection, principal: &str, span: Span<'_>, now: i64, within: Within<'_>) -> Result<Vec<Entry>> {
        super::entries(db, principal, span, now, within)
    }

    #[inline]
    fn brief(db: &Connection, principal: &str, limit: i64, within: Within<'_>) -> Result<Vec<Entry>> {
        super::brief(db, principal, limit, within)
    }

    #[inline]
    fn noted(db: &Connection, principal: &str) -> Result<Vec<Noted>> {
        super::noted(db, principal)
    }
}
