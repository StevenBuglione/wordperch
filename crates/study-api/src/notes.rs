use serde::Deserialize;
use serde::Serialize;
use wordperch_core::db::Db;
use wordperch_core::utf16;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub question: String,
    pub quote: String,
    pub href: String,
    pub start: i32,
    pub end: i32,
    pub created_at: i64,
    pub revision: i32,
    pub reflection: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Revision {
    pub revision: i32,
    pub reflection: String,
    pub created_at: i64,
    pub restored_from: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Change {
    pub revision: i32,
    pub operation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reflection: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restore_revision: Option<i32>,
}

impl Change {
    pub fn valid(&self) -> bool {
        crate::is_uuid(&self.operation_id)
            && self.revision >= 1
            && self.reflection.is_some() != self.restore_revision.is_some()
            && self
                .reflection
                .as_deref()
                .is_none_or(|r| utf16::utf16_len(r) <= 1800 && !r.contains('\0'))
    }
}

pub type Saved = (String, String, String, i64);

pub trait Notes<D: Db> {
    fn recent_saved(db: &D::Conn, reader: &str, edition: &str) -> Result<Vec<Saved>, D::Failure>;
    fn saved_counts(db: &D::Conn, reader: &str, edition: &str) -> Result<Vec<(String, i32)>, D::Failure>;
    fn list(db: &D::Conn, reader: &str, edition: &str) -> Result<Vec<Note>, D::Failure>;
    fn read(db: &D::Conn, reader: &str, edition: &str, id: &str) -> Result<Note, D::Failure>;
    fn save(db: &D::Conn, reader: &str, edition: &str, job: &str, now: i64) -> Result<Note, D::Failure>;
    fn history(db: &D::Conn, reader: &str, edition: &str, id: &str) -> Result<Vec<Revision>, D::Failure>;
    fn change(
        db: &D::Conn,
        reader: &str,
        edition: &str,
        id: &str,
        change: &Change,
        now: i64,
    ) -> Result<Note, D::Failure>;
    fn markdown(note: &Note) -> String;
}
