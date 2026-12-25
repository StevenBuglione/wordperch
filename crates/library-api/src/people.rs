use std::collections::HashMap;
use std::path::Path;

use wordperch_core::db::Db;
use wordperch_library_provider_api::PersonDetail;

pub const BIOGRAPHY_LENGTH: usize = 4000;
pub const PORTRAIT_AGAIN_SECONDS: i64 = 7 * 24 * 60 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Biography,
    Portrait,
    Years,
}

impl Field {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Biography => "biography",
            Self::Portrait => "portrait",
            Self::Years => "years",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Found,
    Own,
    Nothing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Admin,
    Library,
    Source,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    pub kind: Kind,
    pub name: String,
    pub link: Option<String>,
    pub licence: Option<String>,
    pub licence_link: Option<String>,
    pub creator: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Biography {
    pub text: String,
    pub language: Option<String>,
    pub origin: Origin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Portrait {
    pub version: String,
    pub width: i64,
    pub height: i64,
    pub origin: Origin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Years {
    pub born: Option<i64>,
    pub died: Option<i64>,
    pub origin: Origin,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Details {
    pub biography: Option<Biography>,
    pub portrait: Option<Portrait>,
    pub years: Option<Years>,
    pub sort_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Writer {
    pub connection: String,
    pub id: String,
    pub name: String,
    pub pictured: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriterBook {
    pub title: String,
    pub isbn: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourceCredit {
    pub name: String,
    pub link: Option<String>,
    pub licence: Option<String>,
    pub licence_link: Option<String>,
    pub creator: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourceText {
    pub text: String,
    pub language: Option<String>,
    pub credit: SourceCredit,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourceSaid {
    pub source: String,
    pub credit: SourceCredit,
    pub biographies: Vec<SourceText>,
    pub born: Option<i64>,
    pub died: Option<i64>,
    pub sort_name: Option<String>,
    pub pictured: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourcePortrait {
    pub connection: String,
    pub person: String,
    pub source: String,
    pub version: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    Small,
    Large,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub version: String,
    pub width: i64,
    pub height: i64,
    pub small: Vec<u8>,
    pub large: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub version: Option<String>,
    pub checked_at: i64,
}

#[derive(Debug, Clone, Copy)]
pub struct Person<'a> {
    pub connection: &'a str,
    pub id: &'a str,
}

pub trait People<D: Db> {
    fn details(db: &D::Conn, person: Person<'_>, language: &str) -> Result<Details, D::Error>;
    fn found(db: &D::Conn, person: Person<'_>, language: &str) -> Result<Details, D::Error>;
    fn library_said(db: &D::Conn, connection: &str, people: &[PersonDetail], now: i64) -> Result<(), D::Error>;
    fn library_silent(db: &D::Conn, connection: &str) -> Result<(), D::Error>;
    fn library_portraits(db: &D::Conn, connection: &str) -> Result<HashMap<String, Kept>, D::Error>;
    fn keep_library_portrait(
        db: &D::Conn,
        person: Person<'_>,
        picture: Option<&Picture>,
        now: i64,
    ) -> Result<(), D::Error>;
    fn library_portrait_checked(db: &D::Conn, person: Person<'_>, now: i64) -> Result<(), D::Error>;
    fn writes_something(db: &D::Conn, person: Person<'_>) -> Result<bool, D::Error>;
    fn portrait_files(db: &D::Conn) -> Result<Vec<String>, D::Error>;
    fn uploaded(db: &D::Conn, version: &str, size: Size) -> Result<Option<Vec<u8>>, D::Error>;
    fn choice(db: &D::Conn, person: Person<'_>, field: Field) -> Result<Choice, D::Error>;
    fn biography_text(text: &str) -> Option<String>;
    fn choose_biography(
        db: &D::Conn,
        person: Person<'_>,
        text: &str,
        language: Option<&str>,
        now: i64,
    ) -> Result<(), D::Error>;
    fn choose_portrait(db: &D::Conn, person: Person<'_>, picture: &Picture, now: i64) -> Result<(), D::Error>;
    fn show_nothing(db: &D::Conn, person: Person<'_>, field: Field, now: i64) -> Result<(), D::Error>;
    fn show_found(db: &D::Conn, person: Person<'_>, field: Field) -> Result<(), D::Error>;
    fn writers(db: &D::Conn, now: i64) -> Result<Vec<Writer>, D::Error>;
    fn writer_books(db: &D::Conn, person: Person<'_>) -> Result<Vec<WriterBook>, D::Error>;
    fn sources_said(db: &D::Conn, person: Person<'_>, said: &[SourceSaid], now: i64) -> Result<(), D::Error>;
    fn keep_source_portrait(
        db: &D::Conn,
        person: Person<'_>,
        source: &str,
        credit: &SourceCredit,
        picture: &Picture,
        now: i64,
    ) -> Result<(), D::Error>;
    fn source_values(db: &D::Conn) -> Result<Vec<(String, String)>, D::Error>;
    fn source_portraits(db: &D::Conn) -> Result<Vec<SourcePortrait>, D::Error>;
    fn forget_source_portrait(db: &D::Conn, person: Person<'_>, source: &str) -> Result<(), D::Error>;
}

pub trait PortraitFiles: std::fmt::Debug + Send + Sync + Sized + 'static {
    fn new(assets: &Path) -> Self;
    fn has(&self, version: &str) -> bool;
    fn keep(&self, picture: &Picture) -> std::io::Result<()>;
    fn read(&self, version: &str, size: Size) -> std::io::Result<Option<Vec<u8>>>;
    fn keep_only(&self, versions: &[String]) -> std::io::Result<()>;
}
