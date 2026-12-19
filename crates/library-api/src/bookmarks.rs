use serde::Deserialize;
use serde::Serialize;
use wordperch_core::db::Db;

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
    #[expect(clippy::too_many_arguments, reason = "every value the operation stores")]
    fn insert(
        db: &D::Conn,
        principal: &str,
        book: &str,
        edition: &str,
        input: &Input,
        chapter: Option<i32>,
        now: i64,
    ) -> Result<Bookmark, D::Failure>;
    fn delete(db: &D::Conn, principal: &str, id: &str) -> Result<(), D::Failure>;
}
