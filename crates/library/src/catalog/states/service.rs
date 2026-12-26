use super::library_place;
use super::{BookState, Connection, HashMap, LibraryProgress, LivePlace, Position, SectionWords, Summary};
use wordperch_library_api::catalog::query::View;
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
    fn library_progress(
        db: &Connection,
        principal: &str,
        book: &str,
        edition: Option<&str>,
        live: Option<LivePlace<'_>>,
        within: Option<&View>,
    ) -> rusqlite::Result<Option<LibraryProgress>> {
        library_place::library_progress(db, principal, book, edition, live, within)
    }

    #[inline]
    fn library_standing(
        db: &Connection,
        principal: &str,
        book: &str,
        edition: Option<&str>,
        within: Option<&View>,
    ) -> rusqlite::Result<Option<LibraryProgress>> {
        library_place::library_standing(db, principal, book, edition, within)
    }

    #[inline]
    fn only_chapter(db: &Connection, connection: &str, book: &str) -> rusqlite::Result<Option<String>> {
        library_place::only_chapter(db, connection, book)
    }

    #[inline]
    fn keep_only_chapter(db: &Connection, connection: &str, book: &str, chapter: &str) -> rusqlite::Result<()> {
        library_place::keep_only_chapter(db, connection, book, chapter)
    }

    #[inline]
    fn keep_library_place(
        db: &Connection,
        principal: &str,
        book: &str,
        chapter: &str,
        live: LivePlace<'_>,
    ) -> rusqlite::Result<()> {
        library_place::keep_library_place(db, principal, book, chapter, live)
    }

    #[inline]
    fn reading_states(
        db: &Connection,
        principal: &str,
        within: Option<&View>,
    ) -> rusqlite::Result<HashMap<String, BookState>> {
        super::reading_states(db, principal, within)
    }

    #[inline]
    fn reading_state(
        db: &Connection,
        principal: &str,
        book: &str,
        within: Option<&View>,
    ) -> rusqlite::Result<Option<BookState>> {
        super::reading_state(db, principal, book, within)
    }

    #[inline]
    fn opened(db: &Connection, principal: &str, within: Option<&View>) -> rusqlite::Result<Vec<(String, i64)>> {
        super::opened(db, principal, within)
    }

    #[inline]
    fn started<S: std::hash::BuildHasher>(states: &HashMap<String, BookState, S>, order: &[String]) -> Vec<String> {
        super::started::<S>(states, order)
    }

    #[inline]
    fn reading_states_ordered(
        db: &Connection,
        principal: &str,
        within: Option<&View>,
    ) -> rusqlite::Result<(HashMap<String, BookState>, Vec<String>)> {
        super::reading_states_ordered(db, principal, within)
    }
}
