use crate::notes::Note;
use serde::Deserialize;
use serde::Serialize;
use std::collections::HashSet;
use wordperch_core::db::Db;
use wordperch_core::language::Language;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Accept {
    pub operation: String,
    pub ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Accepted {
    pub accepted: Vec<String>,
    pub changed: Vec<Note>,
    #[serde(default)]
    pub removed: Vec<String>,
    #[serde(default)]
    pub stale: Vec<String>,
}

impl Accepted {
    pub fn stored(&self) -> String {
        let mut out = serde_json::Map::new();
        out.insert("accepted".into(), serde_json::json!(self.accepted));
        out.insert(
            "changed".into(),
            serde_json::Value::Array(self.changed.iter().map(Note::stored).collect()),
        );
        if !self.removed.is_empty() {
            out.insert("removed".into(), serde_json::json!(self.removed));
        }
        if !self.stale.is_empty() {
            out.insert("stale".into(), serde_json::json!(self.stale));
        }
        serde_json::Value::Object(out).to_string()
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub id: String,
    pub kind: &'static str,
    pub book_id: String,
    pub note: Note,
    pub other: Option<Note>,
    pub value: Option<String>,
    pub after: Note,
    pub reason: String,
}

pub trait Suggestions<D: Db> {
    fn noted_books(db: &D::Conn, principal: &str) -> Result<Vec<String>, D::Error>;
    fn list<S: std::hash::BuildHasher>(
        db: &D::Conn,
        principal: &str,
        books: Option<&HashSet<String, S>>,
        now: i64,
        language: Language,
    ) -> Result<Vec<Suggestion>, D::Failure>;
    fn skip(db: &D::Conn, principal: &str, id: &str, now: i64) -> Result<(), D::Failure>;
    fn forget_book_results(db: &D::Conn, principal: &str, book: &str) -> Result<(), D::Failure>;
    fn accept(db: &D::Conn, principal: &str, request: &Accept, now: i64) -> Result<Accepted, D::Failure>;
}
