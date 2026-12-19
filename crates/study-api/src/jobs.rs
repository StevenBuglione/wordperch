use serde::Deserialize;
use serde::Serialize;
use wordperch_core::db::Db;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StudyPrompt {
    pub question: String,
    pub quote: String,
    pub href: String,
    pub start: i32,
    pub end: i32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub id: String,
    pub state: String,
    pub result: Option<StudyPrompt>,
    pub reason: Option<String>,
    pub run_at: Option<i64>,
}

pub trait Jobs<D: Db> {
    fn job(db: &D::Conn, user: &str, edition: &str, id: &str, now: i64) -> Result<Status, D::Failure>;
    fn latest(db: &D::Conn, user: &str, edition: &str, href: &str, now: i64) -> Result<Option<Status>, D::Failure>;
    fn cancel(db: &D::Conn, user: &str, edition: &str, id: &str, now: i64) -> Result<Status, D::Failure>;
}
