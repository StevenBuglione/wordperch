use serde::Deserialize;
use serde::Serialize;
use wordperch_core::db::Db;

#[derive(Debug, Clone, Serialize)]
pub struct Curator {
    pub id: String,
    pub name: String,
    pub curator: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CuratorChange {
    pub curator: bool,
}

pub trait Grants<D: Db> {
    fn can_use(db: &D::Conn, principal: &str, profile: &str, scheduled: bool) -> Result<bool, D::Failure>;
    fn curators(db: &D::Conn, source: &str) -> Result<Vec<Curator>, D::Failure>;
    fn set_curator(db: &D::Conn, source: &str, principal: &str, curator: bool, now: i64)
    -> Result<Curator, D::Failure>;
}
