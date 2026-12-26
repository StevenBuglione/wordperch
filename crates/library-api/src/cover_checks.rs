use std::collections::HashMap;

use wordperch_content::cover::{Checked, Owner, borrowed};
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
pub struct Cut {
    pub book: String,
    pub series: String,
    pub chapter: String,
    pub file: Option<String>,
    pub shown: Shown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub copy: String,
    pub digest: Vec<u8>,
    pub changed: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub digest: Vec<u8>,
    pub checked: Option<Checked>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Printed {
    pub copy: String,
    pub digest: Vec<u8>,
    pub print: Vec<u8>,
    pub borrowed: bool,
    pub author: String,
    pub series: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judged {
    pub copy: String,
    pub digest: Vec<u8>,
    pub borrowed: bool,
}

pub fn judged_anew(printed: Vec<Printed>) -> Vec<Judged> {
    let owners: Vec<Owner<'_>> = printed
        .iter()
        .map(|book| Owner {
            print: &book.print,
            author: &book.author,
            series: book.series.as_deref(),
        })
        .collect();
    let found = borrowed(&owners);
    printed
        .into_iter()
        .zip(found)
        .filter(|(book, found)| book.borrowed != *found)
        .map(|(book, borrowed)| Judged {
            copy: book.copy,
            digest: book.digest,
            borrowed,
        })
        .collect()
}

pub trait CoverChecks<D: Db> {
    fn due(db: &D::Conn, view: &View, after: Option<&str>, limit: usize, now: i64) -> Result<Vec<Due>, D::Error>;
    fn due_count(db: &D::Conn, view: &View, now: i64) -> Result<usize, D::Error>;
    fn ever_seen(db: &D::Conn, view: &View) -> Result<bool, D::Error>;
    fn perhaps_cut(db: &D::Conn, view: &View) -> Result<Vec<Cut>, D::Error>;
    fn all_shown(db: &D::Conn) -> Result<Vec<Shown>, D::Error>;
    fn keep(db: &D::Conn, book: &Due, seen: Option<&Seen>, now: i64) -> Result<(), D::Error>;
    fn replaced_file(db: &D::Conn, copy: &str, digest: &[u8]) -> Result<Option<Due>, D::Error>;
    fn printed(db: &D::Conn) -> Result<Vec<Printed>, D::Error>;
    fn keep_borrowed(db: &D::Conn, judged: &[Judged]) -> Result<usize, D::Error>;
    fn cover_states(db: &D::Conn, principal: &str, books: &[&str]) -> Result<HashMap<String, CoverState>, D::Error>;
    fn choose_cover(db: &D::Conn, principal: &str, book: &str, original: bool, now: i64) -> Result<(), D::Error>;
}
