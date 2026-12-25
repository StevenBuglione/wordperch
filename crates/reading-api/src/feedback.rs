use serde::Deserialize;
use serde::Serialize;
use wordperch_core::db::Db;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub reader: String,
    pub kind: String,
    pub book_id: Option<String>,
    pub book_title: Option<String>,
    pub body: String,
    pub diagnostics: Option<String>,
    pub state: String,
    pub created_at: i64,
    pub reply: Option<String>,
    pub reply_up_to: Option<i32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct List {
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub state: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Reply {
    pub body: String,
    #[serde(default)]
    pub up_to_chapter: Option<i32>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Input {
    pub kind: String,
    pub body: String,
    #[serde(default)]
    pub book_id: Option<String>,
    #[serde(default)]
    pub diagnostics: Option<String>,
}

pub trait Feedback<D: Db> {
    fn list(db: &D::Conn) -> Result<List, D::Error>;
    fn unread(db: &D::Conn) -> Result<i64, D::Error>;
    fn mark(db: &D::Conn, id: &str, state: &str, now: i64) -> Result<(), D::Failure>;
    fn reply(db: &D::Conn, id: &str, reply: &str, up_to: Option<i32>, now: i64) -> Result<(), D::Failure>;
    fn send(db: &D::Conn, principal: &str, reader: &str, input: &Input, now: i64) -> Result<Item, D::Failure>;
}
