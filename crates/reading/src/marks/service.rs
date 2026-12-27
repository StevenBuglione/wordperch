use std::collections::HashMap;

use super::{Change, Connection, Ended, Marks, Result, Verdict};
use wordperch_store::Sqlite;

impl<L: wordperch_reading_api::library::Library<Sqlite>> wordperch_reading_api::marks::MarksCalls<Sqlite>
    for crate::Reading<L>
{
    #[inline]
    fn verdicts(db: &Connection, principal: &str, books: &[&str]) -> rusqlite::Result<HashMap<String, Verdict>> {
        super::verdicts(db, principal, books)
    }

    #[inline]
    fn finished_at(db: &Connection, principal: &str, book: &str) -> Result<Option<i64>> {
        super::finished_at(db, principal, book)
    }

    #[inline]
    fn finish_order(db: &Connection, principal: &str) -> Result<Vec<String>> {
        super::finish_order(db, principal)
    }

    #[inline]
    fn marks(db: &Connection, principal: &str, book: &str) -> rusqlite::Result<Marks> {
        super::marks(db, principal, book)
    }

    #[inline]
    fn marked(db: &Connection, principal: &str, mark: &str) -> rusqlite::Result<Vec<String>> {
        super::marked(db, principal, mark)
    }

    #[inline]
    fn reorder_up_next(db: &Connection, principal: &str, books: &[String], now: i64) -> rusqlite::Result<()> {
        super::reorder_up_next(db, principal, books, now)
    }

    #[inline]
    fn mark(db: &Connection, principal: &str, book: &str, change: &Change, now: i64) -> Result<Marks> {
        super::mark::<L>(db, principal, book, change, now)
    }

    #[inline]
    fn finished_on(db: &Connection, principal: &str, book: &str, ended: Ended, now: i64) -> Result<Marks> {
        super::finished_on::<L>(db, principal, book, ended, now)
    }

    #[inline]
    fn start_over(db: &Connection, principal: &str, book: &str) -> rusqlite::Result<()> {
        super::start_over(db, principal, book)
    }
}
