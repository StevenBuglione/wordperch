use wordperch_core::db::Db;

use crate::Section;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Admitted {
    pub section: Section,
    pub readers: Vec<String>,
}

pub trait Access<D: Db> {
    fn viewers(db: &D::Conn, source: &str) -> Result<Vec<String>, D::Failure>;
    fn admitted(db: &D::Conn, source: &str) -> Result<Vec<Admitted>, D::Failure>;
    fn allow(tx: &D::Tx<'_>, source: &str, readers: &[String], now: i64) -> Result<(), D::Failure>;
    fn admit(tx: &D::Tx<'_>, source: &str, section: &str, readers: &[String], now: i64) -> Result<bool, D::Failure>;
}
