use serde::Deserialize;
use serde::Serialize;
use std::collections::HashMap;
use wordperch_core::db::Db;

#[derive(Debug, Clone, Default, Serialize)]
pub struct Marks {
    pub finished: bool,
    pub hidden: bool,
    pub next: bool,
    pub rating: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpNextOrder {
    pub books: Vec<String>,
}

impl UpNextOrder {
    pub fn valid(&self) -> bool {
        self.books.len() <= 200
            && self
                .books
                .iter()
                .all(|b| (1..=64).contains(&wordperch_core::utf16::utf16_len(b)))
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    #[serde(default)]
    pub finished: Option<bool>,
    #[serde(default)]
    pub hidden: Option<bool>,
    #[serde(default)]
    pub next: Option<bool>,
    #[serde(default)]
    pub rating: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ended {
    pub at: i64,
    pub begun: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Verdict {
    pub rating: Option<String>,
    pub finished_at: Option<i64>,
}

pub trait MarksCalls<D: Db> {
    fn verdicts(db: &D::Conn, principal: &str, books: &[&str]) -> Result<HashMap<String, Verdict>, D::Error>;
    fn finished_at(db: &D::Conn, principal: &str, book: &str) -> Result<Option<i64>, D::Failure>;
    fn finish_order(db: &D::Conn, principal: &str) -> Result<Vec<String>, D::Failure>;
    fn marks(db: &D::Conn, principal: &str, book: &str) -> Result<Marks, D::Error>;
    fn marked(db: &D::Conn, principal: &str, mark: &str) -> Result<Vec<String>, D::Error>;
    fn reorder_up_next(db: &D::Conn, principal: &str, books: &[String], now: i64) -> Result<(), D::Error>;
    fn mark(db: &D::Conn, principal: &str, book: &str, change: &Change, now: i64) -> Result<Marks, D::Failure>;
    fn finished_on(db: &D::Conn, principal: &str, book: &str, ended: Ended, now: i64) -> Result<Marks, D::Failure>;
    fn start_over(db: &D::Conn, principal: &str, book: &str) -> Result<(), D::Error>;
}
