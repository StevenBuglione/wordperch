use serde::Serialize;
use wordperch_core::db::Db;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub id: String,
    pub generation: i64,
    pub origin: String,
    pub install_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ArchiveCounts {
    pub readers: i64,
    pub titles: i64,
    pub checkpoints: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub review_id: String,
    pub current_generation: i64,
    pub next_generation: i64,
    pub origin: String,
    pub version: String,
    pub available_libraries: usize,
    pub archived: ArchiveCounts,
    pub expires_at: i64,
    pub matches_current_installation: bool,
}

#[derive(Debug, Clone)]
pub struct Reviewed<'a> {
    pub origin: &'a str,
    pub install_id: &'a str,
    pub version: &'a str,
    pub libraries: usize,
}

#[derive(Debug, Clone)]
pub struct Review {
    pub previous: String,
    pub origin: String,
    pub install_id: String,
    pub activated: Option<String>,
}

pub trait SourceCalls<D: Db> {
    fn base_url(db: &D::Conn, connection: &str) -> Result<Option<String>, D::Error>;
    fn origin(value: &str, allow_http: bool) -> Option<String>;
    fn active(db: &D::Conn) -> Result<Option<Source>, D::Error>;
    fn active_or_install(tx: &D::Tx<'_>, origin: &str) -> Result<Source, D::Failure>;
    fn connect(
        tx: &D::Tx<'_>,
        existing: Option<&str>,
        origin: &str,
        install_id: Option<&str>,
    ) -> Result<(), D::Failure>;
    fn review(tx: &D::Tx<'_>, token: &str, next: &Reviewed<'_>, now: i64) -> Result<Preview, D::Failure>;
    fn reviewed(db: &D::Conn, token: &str, id: &str, now: i64) -> Result<Review, D::Failure>;
    fn activate(tx: &D::Tx<'_>, token: &str, id: &str, now: i64) -> Result<i64, D::Failure>;
}
