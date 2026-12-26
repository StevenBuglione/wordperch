use super::{
    Author, Book, Brief, Condition, Connection, Genre, Group, Grouping, HashMap, Page, Query, Series, SeriesTotal,
    Shown, View, Writers,
};
use wordperch_store::Sqlite;

impl wordperch_library_api::catalog::query::QueryCalls<Sqlite> for crate::Library {
    #[inline]
    fn qualify(id: &str) -> String {
        super::qualify(id)
    }

    #[inline]
    fn parse(id: &str) -> Option<&str> {
        super::parse(id)
    }

    #[inline]
    fn view_visible_books(this: &View, db: &Connection, ids: &[String]) -> rusqlite::Result<Vec<String>> {
        super::view_visible_books(this, db, ids)
    }

    #[inline]
    fn view_whole_books(this: &View, db: &Connection, ids: &[String]) -> rusqlite::Result<Vec<String>> {
        super::view_whole_books(this, db, ids)
    }

    #[inline]
    fn fts_query(text: &str, columns: Option<&str>) -> Option<String> {
        super::fts_query(text, columns)
    }

    #[inline]
    fn view_books(this: &View, db: &Connection, query: &Query) -> rusqlite::Result<Page> {
        super::view_books(this, db, query)
    }

    #[inline]
    fn view_counts(this: &View, db: &Connection, query: &Query, groups: &[&[String]]) -> rusqlite::Result<Vec<i64>> {
        super::view_counts(this, db, query, groups)
    }

    #[inline]
    fn view_series(this: &View, db: &Connection, matched: Option<&str>) -> rusqlite::Result<Vec<Series>> {
        super::view_series(this, db, matched)
    }

    #[inline]
    fn view_authors(this: &View, db: &Connection) -> rusqlite::Result<Vec<Author>> {
        super::view_authors(this, db)
    }

    #[inline]
    fn view_writers(this: &View, db: &Connection, books: &[&str]) -> rusqlite::Result<Writers> {
        super::view_writers(this, db, books)
    }

    #[inline]
    fn view_genres(this: &View, db: &Connection) -> rusqlite::Result<Vec<Genre>> {
        super::view_genres(this, db)
    }

    #[inline]
    fn genre_spellings(db: &Connection, name: &str) -> rusqlite::Result<Vec<String>> {
        super::genre_spellings(db, name)
    }

    #[inline]
    fn view_groups(
        this: &View,
        db: &Connection,
        by: Grouping,
        only: Option<&[String]>,
    ) -> rusqlite::Result<Vec<Group>> {
        super::view_groups(this, db, by, only)
    }

    #[inline]
    fn view_ids(this: &View, db: &Connection, query: &Query) -> rusqlite::Result<Vec<String>> {
        super::view_ids(this, db, query)
    }

    #[inline]
    fn view_briefs(this: &View, db: &Connection, books: &[&str]) -> rusqlite::Result<HashMap<String, Brief>> {
        super::view_briefs(this, db, books)
    }

    #[inline]
    fn view_permits(this: &View, book: &Book) -> bool {
        super::view_permits(this, book)
    }

    #[inline]
    fn view_allows(this: &View, db: &Connection, book: &Book) -> rusqlite::Result<bool> {
        super::view_allows(this, db, book)
    }

    #[inline]
    fn view_shown(this: &View, db: &Connection) -> rusqlite::Result<Shown> {
        super::view_shown(this, db)
    }

    #[inline]
    fn view_borrows(this: &View, db: &Connection, lender: &str, book: &str) -> rusqlite::Result<bool> {
        super::view_borrows(this, db, lender, book)
    }

    #[inline]
    fn view_book(this: &View, db: &Connection, person: &str, id: &str) -> rusqlite::Result<Option<Book>> {
        super::view_book(this, db, person, id)
    }

    #[inline]
    fn series_of(
        this: &View,
        db: &Connection,
        connection: &str,
        books: &[String],
    ) -> rusqlite::Result<Vec<(String, String)>> {
        super::series_of(this, db, connection, books)
    }

    #[inline]
    fn writers_of(this: &View, db: &Connection, books: &[String]) -> rusqlite::Result<HashMap<String, Vec<String>>> {
        super::writers_of(this, db, books)
    }

    #[inline]
    fn book(db: &Connection, connection: &str, id: &str) -> rusqlite::Result<Option<Book>> {
        super::book(db, connection, id)
    }

    #[inline]
    fn book_of(db: &Connection, person: &str, id: &str) -> rusqlite::Result<Option<Book>> {
        super::book_of(db, person, id)
    }

    #[inline]
    fn book_by_copy(db: &Connection, id: &str, copy: &str) -> rusqlite::Result<Option<Book>> {
        super::book_by_copy(db, id, copy)
    }

    #[inline]
    fn rule_condition(
        rules: &crate::shelves::Rules,
        connection: &str,
        reader: &str,
        wpm: i64,
        today: i64,
    ) -> Condition {
        super::rule_condition(rules, connection, reader, wpm, today)
    }

    #[inline]
    fn series_total(db: &Connection, connection: &str, id: &str, now: i64) -> rusqlite::Result<Option<SeriesTotal>> {
        super::series_total(db, connection, id, now)
    }

    #[inline]
    fn keep_series_total(
        db: &Connection,
        connection: &str,
        upstream: &str,
        total: Option<i32>,
        summary: Option<&str>,
        now: i64,
    ) -> rusqlite::Result<()> {
        super::keep_series_total(db, connection, upstream, total, summary, now)
    }
}
