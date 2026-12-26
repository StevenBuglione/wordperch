use wordperch_core::db::Db;

use crate::{Identifier, Kind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    Adaptation,
    LooselyBased,
    Novelisation,
    About,
}

impl Relation {
    pub const ALL: [Self; 4] = [Self::Adaptation, Self::LooselyBased, Self::Novelisation, Self::About];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Adaptation => "ADAPTATION",
            Self::LooselyBased => "LOOSELY_BASED",
            Self::Novelisation => "NOVELISATION",
            Self::About => "ABOUT",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|relation| relation.name() == name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subject {
    Book(String),
    Series { connection: String, series: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub kind: Kind,
    pub title: String,
    pub year: Option<u16>,
    pub identifiers: Vec<Identifier>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Named {
    Known(String),
    Typed(Identity),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    pub film: Named,
    pub relation: Relation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Film {
    pub id: String,
    pub identity: Identity,
    pub copies: u32,
    pub trailers: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub id: String,
    pub subject: Subject,
    pub relation: Relation,
    pub film: Film,
    pub suggested: Vec<Film>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    pub films: Vec<Film>,
    pub more: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Saved {
    Link(String),
    Already,
    NoSuchFilm,
    NoSuchLink,
}

pub trait Links<D: Db> {
    fn of(db: &D::Conn, subjects: &[Subject]) -> Result<Vec<Link>, D::Failure>;
    fn search(db: &D::Conn, words: &str, most: u32) -> Result<Found, D::Failure>;
    fn add(
        tx: &D::Tx<'_>,
        id: &str,
        subject: &Subject,
        wanted: &Wanted,
        by: &str,
        now: i64,
    ) -> Result<Saved, D::Failure>;
    fn relink(tx: &D::Tx<'_>, id: &str, wanted: &Wanted, by: &str, now: i64) -> Result<Saved, D::Failure>;
    fn remove(tx: &D::Tx<'_>, id: &str) -> Result<bool, D::Failure>;
}
