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
    #[expect(clippy::too_many_arguments, reason = "the session's own arguments, with the boot")]
    fn start(
        db: &D::Conn,
        edition: &str,
        user: &str,
        web: &[u8],
        title: &str,
        request: &Start<'_>,
        now_ms: i64,
        boot: &str,
    ) -> Result<Snapshot, D::Failure>;
    fn stop(db: &D::Conn, edition: &str, web: &[u8], now_ms: i64, boot: &str) -> Result<(), D::Failure>;
    fn text(db: &D::Conn, access: &Access, href: &str) -> Result<Text, D::Failure>;
    #[expect(clippy::too_many_arguments, reason = "every value the operation stores")]
    fn command(
        db: &D::Conn,
        user: &str,
        access: &Access,
        actor: &str,
        command: &Command,
        now_ms: i64,
        boot: &str,
    ) -> Result<Reply, D::Failure>;
}
