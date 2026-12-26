use serde::Deserialize;
use serde::Serialize;
use wordperch_core::db::Db;

use crate::ReaderEdition;

pub const SCAN_PAGE_DEPTH: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bookmark {
    pub id: String,
    pub book_id: String,
    pub href: String,
    pub offset: i32,
    pub excerpt: String,
    pub chapter: Option<i32>,
    pub created_at: i64,
    #[serde(skip)]
    pub edition: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chapter_title: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub href: String,
    pub offset: i32,
    pub excerpt: String,
}

pub trait Bookmarks<D: Db> {
    fn validate(input: &Input) -> Result<(), D::Failure>;
    fn scan_page(href: &str) -> bool;
    fn for_book(db: &D::Conn, principal: &str, book: &str) -> Result<Vec<Bookmark>, D::Error>;
    fn insert(
        db: &D::Conn,
        at: ReaderEdition<'_>,
        input: &Input,
        chapter: Option<i32>,
        now: i64,
    ) -> Result<Bookmark, D::Failure>;
    fn book_of(db: &D::Conn, principal: &str, id: &str) -> Result<String, D::Failure>;
    fn delete(db: &D::Conn, principal: &str, id: &str) -> Result<(), D::Failure>;
}
