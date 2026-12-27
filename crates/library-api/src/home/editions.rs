use super::calendar::{DateDraft, OwnerDate};
use super::date::Date;
use serde::Deserialize;
use serde::Serialize;
use wordperch_core::db::Db;
use wordperch_core::language::Language;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    pub theme: String,
    pub title: String,
    pub why: String,
    pub accent: String,
    pub books: Vec<String>,
    #[serde(default)]
    pub lead: bool,
    #[serde(default)]
    pub pinned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edition {
    pub day: String,
    pub source: String,
    pub rows: Vec<Row>,
}

pub trait Editions<D: Db> {
    fn today(now: i64) -> Date;
    fn add_date(db: &D::Conn, today: Date, draft: DateDraft<'_>, now: i64) -> Result<OwnerDate, D::Failure>;
    fn change_date(db: &D::Conn, today: Date, id: &str, draft: DateDraft<'_>) -> Result<(), D::Failure>;
    fn remove_date(db: &D::Conn, today: Date, id: &str) -> Result<(), D::Failure>;
    fn kept(db: &D::Conn, day: Date) -> Result<Option<Edition>, D::Failure>;
    fn for_day(db: &D::Conn, connection: &str, day: Date, now: i64) -> Result<Edition, D::Failure>;
    fn said(db: &D::Conn, edition: Edition, language: Language) -> Result<Edition, D::Failure>;
    fn run(db: &D::Conn, connection: &str, today: Date, now: i64) -> Result<(), D::Failure>;
}
