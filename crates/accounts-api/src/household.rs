use serde::Deserialize;
use serde::Serialize;
use wordperch_core::db::Db;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Found {
    #[serde(default)]
    pub libraries: Vec<String>,
    #[serde(default)]
    pub books: i32,
    #[serde(default)]
    pub titles: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Step {
    pub id: &'static str,
    pub state: &'static str,
}

#[derive(Debug, Serialize)]
pub struct Progress {
    pub steps: Vec<Step>,
    pub next: Option<&'static str>,
    pub ai: &'static str,
    pub found: Option<Found>,
    pub readers: i64,
    pub invitations: i64,
    pub dismissed: bool,
    pub finished: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    #[serde(default)]
    pub step: Option<String>,
    pub action: String,
}

pub trait Household<D: Db> {
    fn setting(db: &D::Conn, name: &str) -> Result<Option<String>, D::Failure>;
    fn set_setting(db: &D::Conn, name: &str, value: &str) -> Result<(), D::Failure>;
    fn record_found(tx: &D::Tx<'_>, found: &Found) -> Result<(), D::Failure>;
    fn progress(db: &D::Conn) -> Result<Progress, D::Failure>;
    fn change(tx: &D::Tx<'_>, change: &Change) -> Result<Progress, D::Failure>;
}
