use std::collections::HashMap;

use wordperch_content::cover::Checked;
use wordperch_core::db::Db;

use crate::catalog::query::View;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoverState {
    None,
    Replaced,
    Original,
}

impl CoverState {
    pub const fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Replaced => "replaced",
            Self::Original => "original",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Due {
    pub copy: String,
    pub series: String,
    pub chapter: String,
    pub changed: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub digest: Vec<u8>,
    pub checked: Option<Checked>,
}

pub trait CoverChecks<D: Db> {
    fn due(db: &D::Conn, view: &View, after: Option<&str>, limit: usize, now: i64) -> Result<Vec<Due>, D::Error>;
    fn due_count(db: &D::Conn, view: &View, now: i64) -> Result<usize, D::Error>;
    fn ever_seen(db: &D::Conn, view: &View) -> Result<bool, D::Error>;
    fn keep(db: &D::Conn, book: &Due, seen: Option<&Seen>, now: i64) -> Result<(), D::Error>;
    fn replaced_file(db: &D::Conn, copy: &str, digest: &[u8]) -> Result<Option<Due>, D::Error>;
    fn find_borrowed(db: &D::Conn) -> Result<usize, D::Error>;
    fn cover_states(db: &D::Conn, principal: &str, books: &[&str]) -> Result<HashMap<String, CoverState>, D::Error>;
    fn choose_cover(db: &D::Conn, principal: &str, book: &str, original: bool, now: i64) -> Result<(), D::Error>;
}
