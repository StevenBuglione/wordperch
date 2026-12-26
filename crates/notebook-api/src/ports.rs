use wordperch_core::db::Db;
use wordperch_library_api::notes::Note;

use crate::{Place, Reading};

pub type Spot = (i32, i32);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotedBook {
    pub book: String,
    pub notes: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub message: String,
    pub thread: String,
    pub text: String,
    pub href: Option<String>,
    pub start: Option<i64>,
    pub chapter: Option<i64>,
    pub created_at: i64,
}

pub trait Ports<D: Db> {
    fn work(db: &D::Conn, book: &str) -> Result<String, D::Failure>;
    fn title(db: &D::Conn, book: &str) -> Result<String, D::Failure>;
    fn private(db: &D::Conn, reader: &str, book: &str) -> Result<bool, D::Failure>;
    fn noted_books(db: &D::Conn, reader: &str) -> Result<Vec<NotedBook>, D::Failure>;
    fn notes(db: &D::Conn, reader: &str, book: &str) -> Result<Vec<Note>, D::Failure>;
    fn asked(db: &D::Conn, reader: &str, book: &str, by: Option<&Place>) -> Result<Vec<Asked>, D::Failure>;
    fn here(db: &D::Conn, reader: &str, book: &str) -> Result<Option<Place>, D::Failure>;
    fn carried(db: &D::Conn, place: &Place, edition: &str) -> Result<Option<Spot>, D::Failure>;
    fn reading(db: &D::Conn, reader: &str, book: &str, questions: &[&str]) -> Result<Reading, D::Failure>;
    fn passed(db: &D::Conn, here: &Place, ends: &[(String, i32)]) -> Result<Vec<bool>, D::Failure>;
}
