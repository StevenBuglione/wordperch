use serde::Serialize;
use wordperch_core::db::Db;
use wordperch_core::reading::shared::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Access {
    pub device: String,
    pub edition: String,
    pub web_session: Vec<u8>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub device_id: String,
    pub session_id: String,
    pub title: String,
    pub href: String,
    pub offset: i32,
    pub wpm: i32,
    pub playing: bool,
    pub started_at: i64,
    pub writer: String,
    pub epoch: String,
    pub revision: i32,
    pub pending: Option<String>,
    pub lease_until: i64,
    pub server_time: i64,
    pub has_next: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reply {
    pub accepted_revision: i32,
    pub snapshot: Snapshot,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Text {
    pub session_id: String,
    pub href: String,
    pub text: String,
    pub sha256: String,
}

#[derive(Debug, Clone, Copy)]
pub struct Owner<'a> {
    pub edition: &'a str,
    pub user: &'a str,
    pub web: &'a [u8],
    pub title: &'a str,
}

#[derive(Debug, Clone, Copy)]
pub struct Sender<'a> {
    pub user: &'a str,
    pub access: &'a Access,
    pub actor: &'a str,
}

#[derive(Debug, Clone)]
pub struct Start<'a> {
    pub device: &'a str,
    pub href: &'a str,
    pub offset: i32,
    pub wpm: i32,
}

pub trait Shared<D: Db> {
    fn web_access(db: &D::Conn, edition: &str, web: &[u8], now_ms: i64) -> Result<Option<Access>, D::Failure>;
    fn tv_access(db: &D::Conn, verifier: &[u8], now_ms: i64) -> Result<Option<Access>, D::Failure>;
    fn snapshot(db: &D::Conn, access: &Access, now_ms: i64, boot: &str) -> Result<Snapshot, D::Failure>;
    fn start(
        db: &D::Conn,
        owner: Owner<'_>,
        request: &Start<'_>,
        now_ms: i64,
        boot: &str,
    ) -> Result<Snapshot, D::Failure>;
    fn stop(db: &D::Conn, edition: &str, web: &[u8], now_ms: i64, boot: &str) -> Result<(), D::Failure>;
    fn text(db: &D::Conn, access: &Access, href: &str) -> Result<Text, D::Failure>;
    fn command(
        db: &D::Conn,
        sender: Sender<'_>,
        command: &Command,
        now_ms: i64,
        boot: &str,
    ) -> Result<Reply, D::Failure>;
}
