use crate::Hosts;
use serde::Deserialize;
use serde::Serialize;
use wordperch_core::db::Db;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Input {
    pub label: String,
    #[serde(default)]
    pub allow_changes: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Change {
    pub allow_changes: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Token {
    pub id: String,
    pub label: String,
    pub hint: String,
    pub allow_changes: bool,
    pub created_at: i64,
    pub last_used_at: Option<i64>,
    pub revoked_at: Option<i64>,
    pub changes: i64,
    pub recent: Vec<Activity>,
}

#[derive(Debug, Clone, Serialize)]
pub struct List {
    pub tokens: Vec<Token>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Created {
    pub token: Token,
    pub secret: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub tool: String,
    pub book_id: Option<String>,
    pub summary: String,
    pub at: i64,
}

pub trait AgentTokensCalls<D: Db, I: Hosts<D>> {
    fn allow_changes(db: &D::Conn, principal: &str, id: &str, allow: bool) -> Result<Token, D::Failure>;
    fn create(db: &D::Conn, principal: &str, label: &str, allow_changes: bool, now: i64)
    -> Result<Created, D::Failure>;
    fn list(db: &D::Conn, principal: &str) -> Result<List, D::Failure>;
    fn revoke(db: &D::Conn, principal: &str, id: &str, now: i64) -> Result<(), D::Failure>;
}
