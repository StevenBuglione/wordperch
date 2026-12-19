use serde::Serialize;
use wordperch_core::db::Db;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Download {
    pub book_id: String,
    pub title: String,
    pub downloaded_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Password {
    pub id: String,
    pub label: String,
    pub login: String,
    pub created_at: i64,
    pub last_used_at: Option<i64>,
    pub revoked_at: Option<i64>,
    pub downloads: i64,
    pub recent: Vec<Download>,
}

#[derive(Debug, Clone, Serialize)]
pub struct List {
    pub passwords: Vec<Password>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Created {
    pub password: Password,
    pub secret: String,
}

pub trait ReadingApps<D: Db> {
    fn create(db: &D::Conn, principal: &str, label: &str, now: i64) -> Result<Created, D::Failure>;
    fn list(db: &D::Conn, principal: &str) -> Result<List, D::Failure>;
    fn revoke(db: &D::Conn, principal: &str, id: &str, now: i64) -> Result<(), D::Failure>;
}
