use std::path::Path;
use wordperch_core::db::Db;

pub const PLUGIN_OFF: &str = "library_plugin_off";

pub const DOWN: [&str; 3] = ["upstream_unavailable", "upstream_dns_error", PLUGIN_OFF];

pub const REFUSALS: [&str; 2] = ["book_not_found", "download_denied"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub sha256: String,
    pub bytes: i64,
    pub last_read_at: i64,
}

pub trait Offline<D: Db> {
    fn confirm(db: &D::Conn, principal: &str, work: &str, title: &str, now: i64) -> Result<(), D::Error>;
    fn forget_reader(db: &D::Conn, principal: &str) -> Result<(), D::Error>;
    fn revoke(db: &D::Conn, principal: &str, work: &str) -> Result<(), D::Error>;
    fn title(db: &D::Conn, principal: &str, work: &str, now: i64) -> Result<Option<String>, D::Error>;
    fn books(db: &D::Conn, principal: &str, now: i64) -> Result<Vec<(String, String)>, D::Error>;
    fn is_digest(sha: &str) -> bool;
    fn original(originals: &Path, sha: &str) -> std::path::PathBuf;
    fn copy(db: &D::Conn, work: &str, originals: &Path) -> Result<Option<(String, String, String)>, D::Error>;
    fn copy_of_reader(
        db: &D::Conn,
        principal: &str,
        work: &str,
        originals: &Path,
    ) -> Result<Option<(String, String, String)>, D::Error>;
    fn kept(db: &D::Conn, sha: &str, bytes: i64, now: i64) -> Result<(), D::Error>;
    fn read(db: &D::Conn, sha: &str, now: i64) -> Result<(), D::Error>;
    fn opened_again(db: &D::Conn, sha: &str, now: i64) -> Result<(), D::Error>;
    fn held(db: &D::Conn, sha: &str) -> Result<bool, D::Error>;
    fn reconcile(db: &D::Conn, originals: &Path, now: i64) -> Result<(), D::Error>;
    fn used(db: &D::Conn) -> Result<i64, D::Error>;
    fn candidates<S: std::hash::BuildHasher>(
        db: &D::Conn,
        protected: &std::collections::HashSet<String, S>,
    ) -> Result<Vec<Candidate>, D::Error>;
    fn evict(db: &D::Conn, candidate: &Candidate, now: i64) -> Result<bool, D::Error>;
}
