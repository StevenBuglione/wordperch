use wordperch_core::db::Db;

use crate::Ask;
use crate::records::{BookRecord, Identifier};
use crate::source::{Answer, Introduction};

pub const MOST_OFFERED: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Book<'a> {
    pub connection: &'a str,
    pub id: &'a str,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Said {
    pub title: String,
    pub named_after_file: bool,
    pub authors: Vec<String>,
    pub identifiers: Vec<Identifier>,
    pub language: Option<String>,
    pub published: Option<String>,
    pub series: Option<String>,
    pub number: Option<f64>,
}

#[derive(Debug)]
pub struct Heard<'a> {
    pub ask: &'a Ask,
    pub source: &'a Introduction,
    pub answer: Answer<Vec<BookRecord>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Known {
    Looking,
    Certain,
    Asking,
    Unknown,
    Left,
}

impl Known {
    pub const ALL: [Self; 5] = [Self::Looking, Self::Certain, Self::Asking, Self::Unknown, Self::Left];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Looking => "looking",
            Self::Certain => "certain",
            Self::Asking => "asking",
            Self::Unknown => "unknown",
            Self::Left => "left",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|known| known.name() == name)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Offered {
    pub id: String,
    pub source: String,
    pub name: String,
    pub record: BookRecord,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub id: String,
    pub books: Vec<Offered>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Done,
    NoSuchOffer,
    NotOffered,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lookup {
    pub known: Known,
    pub filling: bool,
    pub asked: bool,
    pub question: Option<Offer>,
    pub silent: Vec<String>,
    pub nobody_answered: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BookFinding {
    pub source: String,
    pub version: String,
    pub record: BookRecord,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fetched {
    pub source: String,
    pub version: String,
    pub records: Vec<BookRecord>,
}

pub trait Books<D: Db> {
    fn waiting(
        db: &D::Conn,
        connection: &str,
        books: &[String],
        sources: &[&Introduction],
        now: i64,
    ) -> Result<Vec<String>, D::Error>;
    fn begin(db: &D::Conn, book: Book<'_>) -> Result<(), D::Error>;
    fn ask_next(
        db: &D::Conn,
        book: Book<'_>,
        said: &Said,
        sources: &[&Introduction],
        now: i64,
    ) -> Result<Option<Ask>, D::Error>;
    fn heard(db: &D::Conn, book: Book<'_>, said: &Said, heard: Heard<'_>, now: i64) -> Result<(), D::Error>;
    fn advised(
        db: &D::Conn,
        book: Book<'_>,
        said: &Said,
        number: &Identifier,
        fetched: Vec<Fetched>,
        now: i64,
    ) -> Result<bool, D::Error>;
    fn settle(
        db: &D::Conn,
        book: Book<'_>,
        sources: &[&Introduction],
        may_ask: bool,
        now: i64,
    ) -> Result<Known, D::Failure>;
    fn allowance(db: &D::Conn, source: &Introduction, now: i64) -> Result<u32, D::Error>;
    fn noted(db: &D::Conn, source: &str, answer: &Answer<Vec<BookRecord>>, now: i64) -> Result<(), D::Error>;
    fn names(db: &D::Conn) -> Result<Vec<(String, String)>, D::Error>;
    fn lookup(db: &D::Conn, book: Book<'_>) -> Result<Option<Lookup>, D::Error>;
    fn found(db: &D::Conn, book: Book<'_>) -> Result<Vec<BookFinding>, D::Error>;
    fn answered_books(db: &D::Conn, connection: &str) -> Result<Vec<String>, D::Error>;
    fn offer(db: &D::Conn, book: Book<'_>, found: Vec<(String, Vec<BookRecord>)>) -> Result<Offer, D::Failure>;
    fn choose(db: &D::Conn, book: Book<'_>, offer: &str, chosen: Option<&str>, now: i64) -> Result<Choice, D::Failure>;
    fn again(db: &D::Conn, book: Book<'_>, everything: bool) -> Result<(), D::Error>;
    fn leave(db: &D::Conn, book: Book<'_>) -> Result<(), D::Error>;
    fn keep_only(db: &D::Conn, connection: &str, books: &[String]) -> Result<(), D::Error>;
}
