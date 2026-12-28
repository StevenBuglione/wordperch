use serde::Serialize;
use wordperch_core::db::Db;

#[derive(Debug, Clone, Serialize)]
pub struct MatchBook {
    pub work: String,
    pub title: String,
    pub library: String,
    pub writers: Vec<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub recording: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub a: MatchBook,
    pub b: MatchBook,
    pub reason: &'static str,
    pub same_library: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoLink {
    pub work: String,
    pub copy: String,
    pub title: String,
    pub library: String,
    pub joined: String,
    pub link: String,
    pub linked_at: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Decision {
    pub a: MatchBook,
    pub b: MatchBook,
    pub decision: String,
    pub decided_by: Option<String>,
    pub decided_at: i64,
}

#[derive(Debug, Serialize)]
pub struct Matches {
    pub suggestions: Vec<Suggestion>,
    pub links: Vec<AutoLink>,
    pub decisions: Vec<Decision>,
}

pub trait Works<D: Db> {
    fn confirm(db: &D::Conn, a: &str, b: &str, now: i64) -> Result<(), D::Failure>;
    fn identify(db: &D::Conn, copy: &str, digest: &str, now: i64) -> Result<String, D::Failure>;
    fn bind(db: &D::Conn, copy: &str, edition: &str) -> Result<(), D::Error>;
    fn settled(db: &D::Conn, copy: &str, digest: &str, edition: &str) -> Result<Option<String>, D::Failure>;
    fn canonical(db: &D::Conn, work: &str) -> Result<String, D::Error>;
    fn matches(db: &D::Conn, names: &[(String, String)], gone: &str) -> Result<Matches, D::Error>;
    fn split(db: &D::Conn, work: &str, copy: &str, now: i64) -> Result<String, D::Failure>;
    fn decide_different(db: &D::Conn, a: &str, b: &str, now: i64) -> Result<(), D::Failure>;
    fn reverse(db: &D::Conn, a: &str, b: &str) -> Result<(), D::Failure>;
}
