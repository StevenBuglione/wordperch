use wordperch_core::db::Db;

use crate::{File, Relation, Subject};

pub const GROWN_UP: u8 = 18;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ages {
    pub below: u8,
    pub unknown: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewer<'a> {
    pub reader: &'a str,
    pub sources: &'a [String],
    pub ages: Option<Ages>,
    pub shared: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub work: String,
    pub title: String,
    pub year: Option<u16>,
    pub series: bool,
    pub relation: Relation,
    pub trailer: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trailer {
    pub source: String,
    pub item: String,
    pub file: File,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WithTrailer {
    pub book: String,
    pub work: String,
}

pub trait Trailers<D: Db> {
    fn films(db: &D::Conn, viewer: Viewer<'_>, subjects: &[Subject]) -> Result<Vec<Shown>, D::Failure>;
    fn trailer(db: &D::Conn, viewer: Viewer<'_>, work: &str) -> Result<Option<Trailer>, D::Failure>;
    fn books(db: &D::Conn, viewer: Viewer<'_>) -> Result<Vec<WithTrailer>, D::Failure>;
    fn may_go_on(db: &D::Conn, viewer: Viewer<'_>, trailer: &Trailer) -> Result<bool, D::Failure>;
}
