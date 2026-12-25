use workspace_hack as _;

pub mod books;
#[cfg(feature = "contract")]
pub mod contract;
pub mod records;
pub mod source;

use wordperch_core::db::Db;

pub const LANGUAGES: [&str; 2] = ["en", "es"];
pub const ENGLISH: &str = "en";
pub const LANGUAGE_KEPT_SECONDS: i64 = 90 * 24 * 60 * 60;

use records::{Fact, KnownWork, PersonRecord, PictureLink, Question};
use source::{Answer, Introduction};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject {
    People,
    Books,
}

impl Subject {
    pub const fn name(self) -> &'static str {
        match self {
            Self::People => "people",
            Self::Books => "books",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub id: String,
    pub name: String,
    pub on: bool,
    pub asks: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Who<'a> {
    pub connection: &'a str,
    pub id: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Writer {
    pub connection: String,
    pub id: String,
    pub name: String,
    pub pictured: bool,
}

impl Writer {
    pub fn who(&self) -> Who<'_> {
        Who {
            connection: &self.connection,
            id: &self.id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    pub source: String,
    pub question: Question,
    pub allowance: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub source: String,
    pub name: String,
    pub record: PersonRecord,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Portrait {
    pub source: String,
    pub name: String,
    pub allowance: u32,
    pub picture: PictureLink,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fetched {
    Kept,
    Unusable,
    Busy(u32),
    Failed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceFacts {
    pub name: String,
    pub link: Option<String>,
    pub facts: Vec<Fact>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SamePerson {
    pub connection: String,
    pub person: String,
    pub source: String,
    pub name: String,
    pub record: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Progress {
    pub writers: usize,
    pub waiting: usize,
    pub found: usize,
}

pub trait Sources<D: Db> {
    fn installed(db: &D::Conn, installed: &[Installed]) -> Result<bool, D::Error>;
    fn agree(db: &D::Conn, source: &str, asks: &[String]) -> Result<(), D::Error>;
    fn agree_at_first(db: &D::Conn, source: &str, asks: &[String]) -> Result<(), D::Error>;
    fn withdraw(db: &D::Conn, source: &str) -> Result<(), D::Error>;
    fn allowed(db: &D::Conn, sources: &[&Introduction]) -> Result<Vec<String>, D::Error>;
    fn ordered(db: &D::Conn, subject: Subject, ids: &[String]) -> Result<Vec<String>, D::Error>;
    fn set_order(db: &D::Conn, subject: Subject, ids: &[String]) -> Result<(), D::Error>;
    fn read_in(db: &D::Conn, languages: &[&str], now: i64) -> Result<(), D::Error>;
    fn due<'a>(
        db: &D::Conn,
        writers: &'a [Writer],
        sources: &[&Introduction],
        now: i64,
    ) -> Result<Vec<&'a Writer>, D::Error>;
    fn next(
        db: &D::Conn,
        writer: &Writer,
        works: &[KnownWork],
        sources: &[&Introduction],
        now: i64,
    ) -> Result<Option<Ask>, D::Error>;
    fn answered(
        db: &D::Conn,
        writer: &Writer,
        works: &[KnownWork],
        ask: &Ask,
        answer: Answer<Vec<PersonRecord>>,
        now: i64,
    ) -> Result<(), D::Error>;
    fn spent(db: &D::Conn, source: &str, requests: u32, now: i64) -> Result<(), D::Error>;
    fn findings(db: &D::Conn, who: Who<'_>) -> Result<Vec<Finding>, D::Error>;
    fn same_people(db: &D::Conn) -> Result<Vec<SamePerson>, D::Error>;
    fn known(db: &D::Conn) -> Result<Vec<(String, String)>, D::Error>;
    fn portrait(db: &D::Conn, who: Who<'_>, sources: &[&Introduction], now: i64) -> Result<Option<Portrait>, D::Error>;
    fn portrait_fetched(db: &D::Conn, who: Who<'_>, source: &str, fetched: Fetched, now: i64) -> Result<(), D::Error>;
    fn portrait_lost(db: &D::Conn, who: Who<'_>, source: &str) -> Result<(), D::Error>;
    fn facts(db: &D::Conn, who: Who<'_>) -> Result<Vec<SourceFacts>, D::Error>;
    fn progress(db: &D::Conn, writers: &[Writer], sources: &[&Introduction], now: i64) -> Result<Progress, D::Error>;
}
