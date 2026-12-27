use rusqlite::Connection;
use wordperch_sources_api::Ask;
use wordperch_sources_api::books::{Book, BookFinding, Books, Choice, Fetched, Heard, Known, Lookup, Offer, Said};
use wordperch_sources_api::records::{BookRecord, Identifier};
use wordperch_sources_api::source::{Answer, Introduction};
use wordperch_store::{Result, Sqlite};

use super::offers;
use crate::{Sources, order};

impl Books<Sqlite> for Sources {
    #[inline]
    fn waiting(
        db: &Connection,
        connection: &str,
        books: &[String],
        sources: &[&Introduction],
        now: i64,
    ) -> rusqlite::Result<Vec<String>> {
        offers::waiting(db, connection, books, sources, now)
    }

    #[inline]
    fn begin(db: &Connection, book: Book<'_>) -> rusqlite::Result<()> {
        offers::begin(db, book)
    }

    #[inline]
    fn ask_next(
        db: &Connection,
        book: Book<'_>,
        said: &Said,
        sources: &[&Introduction],
        now: i64,
    ) -> rusqlite::Result<Option<Ask>> {
        super::next(db, book, said, sources, now)
    }

    #[inline]
    fn heard(db: &Connection, book: Book<'_>, said: &Said, heard: Heard<'_>, now: i64) -> rusqlite::Result<()> {
        super::answered(db, book, said, heard, now)
    }

    #[inline]
    fn advised(
        db: &Connection,
        book: Book<'_>,
        said: &Said,
        number: &Identifier,
        fetched: Vec<Fetched>,
        now: i64,
    ) -> rusqlite::Result<bool> {
        super::advised::advised(db, book, said, number, fetched, now)
    }

    #[inline]
    fn settle(db: &Connection, book: Book<'_>, sources: &[&Introduction], may_ask: bool, now: i64) -> Result<Known> {
        offers::settle(db, book, sources, may_ask, now)
    }

    #[inline]
    fn allowance(db: &Connection, source: &Introduction, now: i64) -> rusqlite::Result<u32> {
        order::allowance(db, source, now)
    }

    #[inline]
    fn noted(db: &Connection, source: &str, answer: &Answer<Vec<BookRecord>>, now: i64) -> rusqlite::Result<()> {
        match answer {
            Answer::Busy { wait_seconds } => order::rest(db, source, now + i64::from(*wait_seconds)),
            Answer::Failed(_) => order::failed(db, source, now),
            Answer::Found(_) | Answer::Nothing => order::worked(db, source),
        }
    }

    #[inline]
    fn names(db: &Connection) -> rusqlite::Result<Vec<(String, String)>> {
        offers::names(db)
    }

    #[inline]
    fn lookup(db: &Connection, book: Book<'_>) -> rusqlite::Result<Option<Lookup>> {
        offers::lookup(db, book)
    }

    #[inline]
    fn found(db: &Connection, book: Book<'_>) -> rusqlite::Result<Vec<BookFinding>> {
        super::findings(db, book)
    }

    #[inline]
    fn answered_books(db: &Connection, connection: &str) -> rusqlite::Result<Vec<String>> {
        offers::answered_books(db, connection)
    }

    #[inline]
    fn offer(db: &Connection, book: Book<'_>, found: Vec<(String, Vec<BookRecord>)>) -> Result<Offer> {
        offers::offer(db, book, found)
    }

    #[inline]
    fn choose(db: &Connection, book: Book<'_>, offer: &str, chosen: Option<&str>, now: i64) -> Result<Choice> {
        offers::choose(db, book, offer, chosen, now)
    }

    #[inline]
    fn again(db: &Connection, book: Book<'_>, everything: bool) -> rusqlite::Result<()> {
        offers::again(db, book, everything)
    }

    #[inline]
    fn leave(db: &Connection, book: Book<'_>) -> rusqlite::Result<()> {
        offers::leave(db, book)
    }

    #[inline]
    fn keep_only(db: &Connection, connection: &str, books: &[String]) -> rusqlite::Result<()> {
        offers::keep_only(db, connection, books)
    }
}
