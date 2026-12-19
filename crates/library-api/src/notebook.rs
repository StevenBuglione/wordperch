use crate::notes::Note;
use serde::Deserialize;
use serde::Serialize;
use wordperch_core::db::Db;
use wordperch_core::utf16;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub id: String,
    pub revision: i32,
    pub streak: i32,
    pub due_at: i64,
    pub due: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Grade {
    pub review_id: String,
    pub revision: i32,
    pub recalled: bool,
    pub operation_id: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub book_title: String,
    pub chapter: String,
    pub body: String,
    pub created_at: i64,
    pub kind: &'static str,
    pub quote: Option<String>,
    pub book_id: Option<String>,
    pub href: Option<String>,
    pub revision: Option<i32>,
    pub review: Option<Review>,
    pub placement: Option<String>,
}

impl Entry {
    pub fn study(
        id: String,
        title: String,
        book_title: String,
        chapter: String,
        body: String,
        created_at: i64,
    ) -> Self {
        Self {
            id,
            title,
            book_title,
            chapter,
            body,
            created_at,
            kind: "study",
            quote: None,
            book_id: None,
            href: None,
            revision: None,
            review: None,
            placement: None,
        }
    }

    pub fn own(n: Note, book_title: String, review: Option<Review>) -> Self {
        let chapter = n.chapter.map(|c| format!("Chapter {c}"));
        Self {
            title: chapter.clone().unwrap_or_else(|| "Highlight".into()),
            chapter: chapter.unwrap_or_else(|| n.href.clone()),
            book_title,
            created_at: n.updated_at,
            kind: if utf16::is_blank(&n.body) { "highlight" } else { "note" },
            href: n.placement.is_none().then(|| format!("{}#{}", n.href, n.start)),
            revision: Some(n.revision),
            review,
            placement: n.placement,
            quote: Some(n.quote),
            book_id: Some(n.book_id),
            body: n.body,
            id: n.id,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Page {
    pub notes: Vec<Entry>,
    pub more: bool,
    pub forms: serde_json::Value,
}

pub trait Notebook<D: Db> {
    fn grade(db: &D::Conn, principal: &str, input: &Grade, now: i64) -> Result<Review, D::Failure>;
    fn forms() -> serde_json::Value;
    fn entries(
        db: &D::Conn,
        principal: &str,
        limit: i64,
        before: i64,
        after: &str,
        now: i64,
    ) -> Result<Vec<Entry>, D::Failure>;
    fn brief(db: &D::Conn, principal: &str, limit: i64) -> Result<Vec<Entry>, D::Failure>;
}
