use wordperch_core::db::Db;

use crate::catalog::query::View;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copy {
    pub id: String,
    pub work: String,
    pub series: String,
    pub chapter: String,
    pub connection: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    pub id: String,
    pub connection: String,
    pub section: String,
    pub format: Option<String>,
    pub bytes: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gone {
    pub book: String,
    pub title: String,
    pub author: Option<String>,
}

pub trait Copies<D: Db> {
    fn held(db: &D::Conn, view: &View, principal: &str, work: &str, silent: &[String]) -> Result<Vec<Held>, D::Error>;
    fn last_read(db: &D::Conn, principal: &str, work: &str) -> Result<Vec<String>, D::Error>;
    fn gone(db: &D::Conn, principal: &str) -> Result<Vec<Gone>, D::Error>;
    fn candidates(db: &D::Conn, work: &str, principal: &str, edition: Option<&str>) -> Result<Vec<Copy>, D::Error>;
    fn several(db: &D::Conn, work: &str, principal: &str) -> Result<bool, D::Error>;
    fn of(db: &D::Conn, connection: &str, work: &str) -> Result<Option<Copy>, D::Error>;
    fn all(db: &D::Conn, connection: &str) -> Result<Vec<Copy>, D::Error>;
    fn listed(db: &D::Conn, connection: &str, chapter: &str) -> Result<Option<(String, String)>, D::Error>;
    fn open_to_all(db: &D::Conn, book: &str) -> Result<Option<String>, D::Error>;
    fn added(db: &D::Conn, book: &str) -> Result<Option<(String, bool)>, D::Error>;
    fn private(db: &D::Conn, work: &str) -> Result<bool, D::Error>;
    fn open_to_sources(db: &D::Conn, connection: &str, chapter: &str) -> Result<bool, D::Error>;
    fn alone(db: &D::Conn, connection: &str, chapter: &str) -> Result<bool, D::Error>;
    fn first_of(db: &D::Conn, connection: &str, series: &str) -> Result<Option<Copy>, D::Error>;
    fn find_or_create(
        db: &D::Conn,
        connection: &str,
        series: &str,
        chapter: &str,
        now: i64,
        identified: impl FnOnce() -> Result<Option<String>, D::Error>,
    ) -> Result<Copy, D::Failure>;
}
