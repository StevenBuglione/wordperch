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

#[derive(Clone, Serialize)]
pub struct Created {
    pub password: Password,
    pub secret: String,
}

impl std::fmt::Debug for Created {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Created").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Fetch<'a> {
    pub principal: &'a str,
    pub password: &'a str,
    pub book: &'a str,
    pub title: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Login {
    pub id: String,
    pub principal: String,
    pub verifier: Vec<u8>,
    pub last_used_at: Option<i64>,
}

pub trait ReadingApps<D: Db> {
    fn password(db: &D::Conn, login: &str, connection: &str) -> Result<Option<Login>, D::Failure>;
    fn used(db: &D::Conn, password: &str, now: i64) -> Result<(), D::Failure>;
    fn downloaded(db: &D::Conn, fetch: &Fetch<'_>, now: i64) -> Result<(), D::Failure>;
    fn create(db: &D::Conn, principal: &str, label: &str, now: i64) -> Result<Created, D::Failure>;
    fn list(db: &D::Conn, principal: &str) -> Result<List, D::Failure>;
    fn revoke(db: &D::Conn, principal: &str, id: &str, now: i64) -> Result<(), D::Failure>;
}
