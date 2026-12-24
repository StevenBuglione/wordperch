use super::{BookState, Connection, HashMap, Position, SectionWords, Summary};
use wordperch_store::Sqlite;

impl wordperch_library_api::catalog::states::States<Sqlite> for crate::Library {
    #[inline]
    fn series_changed_at(db: &Connection, connection: &str, series: &str) -> rusqlite::Result<Option<String>> {
        super::series_changed_at(db, connection, series)
    }

    #[inline]
    fn minutes_for(chars: i64) -> i32 {
        super::minutes_for(chars)
    }

    #[inline]
    fn section_words(db: &Connection, edition: &str) -> rusqlite::Result<Vec<SectionWords>> {
        super::section_words(db, edition)
    }

    #[inline]
    fn position(db: &Connection, edition: &str, href: Option<&str>, offset: i32) -> rusqlite::Result<Position> {
        super::position(db, edition, href, offset)
    }

    #[inline]
    fn summaries(db: &Connection, principal: &str, books: &[String]) -> rusqlite::Result<HashMap<String, Summary>> {
        super::summaries(db, principal, books)
    }

    #[inline]
    fn reading_states(
        db: &Connection,
        principal: &str,
        connection: &str,
    ) -> rusqlite::Result<HashMap<String, BookState>> {
        super::reading_states(db, principal, connection)
    }

    #[inline]
    fn opened(db: &Connection, principal: &str) -> rusqlite::Result<Vec<(String, i64)>> {
        super::opened(db, principal)
    }

    #[inline]
    fn started<S: std::hash::BuildHasher>(states: &HashMap<String, BookState, S>, order: &[String]) -> Vec<String> {
        super::started::<S>(states, order)
    }

    #[inline]
    fn reading_states_ordered(
        db: &Connection,
        principal: &str,
        connection: &str,
    ) -> rusqlite::Result<(HashMap<String, BookState>, Vec<String>)> {
        super::reading_states_ordered(db, principal, connection)
    }
}
