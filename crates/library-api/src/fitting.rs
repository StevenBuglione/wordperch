use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ShelfSeries {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Shelf {
    pub books: Vec<ShelfBook>,
    pub series: Vec<ShelfSeries>,
}

pub type Refused = BTreeSet<(About, String)>;

#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub id: String,
    pub name: String,
    pub authors: Vec<String>,
    pub books: usize,
    pub number: Option<f64>,
    pub score: u32,
    pub why: Vec<Why>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    Sure(Candidate),
    Unsure(Vec<Candidate>),
    New,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Renamed {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Joined {
    pub series: Candidate,
    pub number: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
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
    pub credits: Vec<String>,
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
}
