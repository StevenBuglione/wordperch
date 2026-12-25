use serde::Serialize;
use wordperch_core::db::Db;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Now {
    pub device_id: String,
    pub device: String,
    pub live: bool,
    pub mode: Option<String>,
    pub book_id: Option<String>,
    pub title: Option<String>,
    pub chapter: Option<String>,
    pub href: Option<String>,
    pub offset: Option<i32>,
    pub playing: Option<bool>,
    pub passage: Option<String>,
    pub passage_start: Option<i32>,
    pub passage_end: Option<i32>,
    pub updated_at: Option<i64>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Report {
    pub mode: String,
    pub book_id: Option<String>,
    pub edition_id: Option<String>,
    pub title: Option<String>,
    pub chapter: Option<String>,
    pub href: Option<String>,
    pub offset: Option<i32>,
    pub playing: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct Request {
    pub id: String,
    pub action: String,
}

pub trait Remote<D: Db> {
    fn is_uuid(text: &str) -> bool;
    fn now(db: &D::Conn, principal: &str, device: &str, now: i64) -> Result<Now, D::Failure>;
    fn book_of(db: &D::Conn, device: &str) -> Result<Option<String>, D::Failure>;
    fn report(
        db: &D::Conn,
        device: &str,
        principal: &str,
        report: &Report,
        now: i64,
    ) -> Result<Vec<Request>, D::Failure>;
    fn told(db: &D::Conn, device: &str, principal: &str, report: &Report, now: i64) -> Result<(), D::Failure>;
    fn hold(
        db: &D::Conn,
        device: &str,
        principal: &str,
        after: Option<&str>,
        now: i64,
    ) -> Result<Vec<Request>, D::Failure>;
    fn waiting(db: &D::Conn, device: &str, principal: &str, now: i64) -> Result<Vec<Request>, D::Failure>;
    fn left(db: &D::Conn, device: &str) -> Result<(), D::Failure>;
    fn skill(action: &str) -> Option<&'static str>;
    fn field_of(action: &str) -> Option<&str>;
    fn opens(action: &str) -> Option<&str>;
    fn command(db: &D::Conn, principal: &str, device: &str, action: &str, id: &str, now: i64)
    -> Result<(), D::Failure>;
}
