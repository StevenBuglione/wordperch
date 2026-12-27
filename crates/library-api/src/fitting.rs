use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use wordperch_core::db::Db;

use crate::catalog::query::View;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum About {
    Book,
    Series,
    Author,
}

impl About {
    pub const ALL: [Self; 3] = [Self::Book, Self::Series, Self::Author];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Book => "book",
            Self::Series => "series",
            Self::Author => "author",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|about| about.name() == name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lifted {
    Shown,
    Edited(Option<About>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    Identifier,
    Name,
    Author,
    Number,
}

impl Why {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Identifier => "identifier",
            Self::Name => "name",
            Self::Author => "author",
            Self::Number => "number",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Known {
    pub kind: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct NewBook {
    pub id: String,
    pub title: String,
    pub authors: Vec<String>,
    pub identifiers: Vec<Known>,
    pub series: Option<String>,
    pub number: Option<f64>,
    pub language: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ShelfBook {
    pub id: String,
    pub title: String,
    pub authors: Vec<String>,
    pub identifiers: Vec<Known>,
    pub series: Option<String>,
    pub number: Option<f64>,
    pub language: Option<String>,
    pub library: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ShelfSeries {
    pub id: String,
    pub name: String,
    pub library: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Shelf {
    pub books: Vec<ShelfBook>,
    pub series: Vec<ShelfSeries>,
}

pub type Refused = BTreeSet<(About, String)>;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Candidate {
    pub id: String,
    pub name: String,
    pub authors: Vec<String>,
    pub books: usize,
    pub number: Option<f64>,
    pub score: u32,
    pub why: Vec<Why>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    Sure(Candidate),
    Unsure(Vec<Candidate>),
    New,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Renamed {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Joined {
    pub series: Candidate,
    pub number: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Question {
    pub about: About,
    pub subject: String,
    pub candidates: Vec<Candidate>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Fit {
    pub edition: Option<Candidate>,
    pub series: Option<Joined>,
    pub authors: Vec<Renamed>,
    pub question: Option<Question>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Numbers {
    pub missing: Vec<i64>,
    pub double: Vec<f64>,
}

pub trait Fitting {
    fn fit(new: &NewBook, shelf: &Shelf, refused: &Refused) -> Fit;
    fn numbers(shelf: &Shelf, series: &str) -> Numbers;
    fn credits(authors: &[String], renamed: &[Renamed]) -> Vec<String>;
    fn backs(record: &NewBook, about: About, candidate: &Candidate) -> bool;
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Placement {
    pub edition: Option<Candidate>,
    pub series: Option<Joined>,
    pub authors: Vec<Renamed>,
    pub by_person: Vec<About>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Placed {
    pub placement: Option<Placement>,
    pub question: Option<(String, Question)>,
    pub asked: bool,
    pub undone: bool,
    pub waiting: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Copy<'a> {
    pub id: &'a str,
    pub main_library: &'a str,
    pub private: bool,
    pub now: i64,
}

pub trait Placing<D: Db> {
    fn shelf(db: &D::Conn, view: &View, private: bool) -> Result<Shelf, D::Failure>;
    fn refused(db: &D::Conn, copy: &str) -> Result<Refused, D::Failure>;
    fn placed(db: &D::Conn, copy: &str) -> Result<Option<Placed>, D::Failure>;
    fn place(db: &D::Conn, copy: Copy<'_>, fit: &Fit, ask: bool) -> Result<Placement, D::Failure>;
    fn lift(db: &D::Conn, copy: Copy<'_>, why: Lifted) -> Result<(), D::Failure>;
    fn wait(db: &D::Conn, copy: &str) -> Result<(), D::Failure>;
    fn leave(db: &D::Conn, copy: &str) -> Result<(), D::Failure>;
    fn chosen(
        db: &D::Conn,
        view: &View,
        copy: Copy<'_>,
        about: About,
        id: &str,
    ) -> Result<Option<Candidate>, D::Failure>;
    fn answer(
        db: &D::Conn,
        copy: Copy<'_>,
        question: &str,
        chosen: Option<&Candidate>,
    ) -> Result<Placement, D::Failure>;
    fn credit(db: &D::Conn, view: &View, copy: Copy<'_>, writers: &[(String, String)]) -> Result<(), D::Failure>;
    fn undo(db: &D::Conn, copy: Copy<'_>) -> Result<Placement, D::Failure>;
    fn held(db: &D::Conn, view: &View, main_library: &str, series: &str) -> Result<Numbers, D::Failure>;
}
