use crate::home::date::Date;
use crate::notebook::Within;
use serde::Deserialize;
use serde::Serialize;
use wordperch_core::db::Db;
use wordperch_core::language::Language;

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Filter {
    #[serde(default)]
    pub q: String,
    #[serde(default)]
    pub book: Option<String>,
    #[serde(default)]
    pub tag: Option<String>,
    #[serde(default)]
    pub from: Option<i64>,
    #[serde(default)]
    pub to: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportRequest {
    pub format: String,
    #[serde(default)]
    pub filter: Filter,
    #[serde(skip)]
    pub language: Language,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Highlight {
    pub id: String,
    pub book_id: String,
    pub book_title: String,
    pub chapter: Option<i32>,
    pub href: Option<String>,
    pub quote: String,
    pub note: String,
    pub tags: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(skip)]
    pub edition: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chapter_title: Option<String>,
    #[serde(skip)]
    pub place: (i64, i32),
}

#[derive(Debug, Clone, Serialize)]
pub struct BookCount {
    pub id: String,
    pub title: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Page {
    pub highlights: Vec<Highlight>,
    pub next: Option<String>,
    pub total: usize,
    pub books: Vec<BookCount>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Older {
    pub id: String,
    pub book: String,
    pub edition: String,
    pub href: String,
    pub start: i32,
    pub is_placed: bool,
    pub quote: String,
    pub chapter: Option<i32>,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Newest {
    pub book: String,
    pub chapter: Option<i32>,
    pub quote: String,
    pub note: String,
    pub created_at: i64,
}

pub const DAYS_UNTIL_OLDER: i64 = 60;

pub trait Highlights<D: Db> {
    fn filter_checked(this: &Filter) -> Result<Filter, D::Failure>;
    fn export_request_checked(this: &ExportRequest) -> Result<ExportRequest, D::Failure>;
    fn page(
        db: &D::Conn,
        principal: &str,
        filter: &Filter,
        after: Option<&str>,
        within: Within<'_>,
    ) -> Result<Page, D::Failure>;
    fn newest(db: &D::Conn, principal: &str, most: usize) -> Result<Vec<Newest>, D::Error>;
    fn older(db: &D::Conn, principal: &str, now: i64, day: Date) -> Result<Vec<Older>, D::Error>;
    fn brought_back(db: &D::Conn, principal: &str, day: Date) -> Result<Option<Option<Older>>, D::Error>;
    fn bring_back(db: &D::Conn, principal: &str, day: Date, note: Option<&str>) -> Result<(), D::Error>;
    fn file(
        db: &D::Conn,
        principal: &str,
        request: &ExportRequest,
        now: i64,
        within: Within<'_>,
    ) -> Result<(Vec<u8>, String), D::Failure>;
}
