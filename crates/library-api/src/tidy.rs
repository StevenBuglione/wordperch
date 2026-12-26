use wordperch_core::db::Db;

pub const MOST_SUGGESTED: usize = 200;
pub const MOST_COVERS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum About {
    Author,
    Series,
}

impl About {
    pub const ALL: [Self; 2] = [Self::Author, Self::Series];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Author => "author",
            Self::Series => "series",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Place {
    pub connection: String,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    pub place: Place,
    pub source: String,
    pub record: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Side {
    pub place: Place,
    pub name: String,
    pub books: usize,
    pub covers: Vec<String>,
    pub titles: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Certainty {
    Spelling,
    Likely,
    Guess,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Reason {
    Spelling,
    Shortened,
    Turned,
    Name,
    Author,
    Fills(i64),
    Source(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    pub id: String,
    pub about: About,
    pub certainty: Certainty,
    pub sides: Vec<Side>,
    pub stays: usize,
    pub why: Vec<Reason>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub id: String,
    pub about: About,
    pub apart: bool,
    pub name: String,
    pub names: Vec<String>,
    pub books: usize,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tidied {
    pub suggestions: Vec<Suggestion>,
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Join { stays: usize },
    JoinItself { stays: usize },
    KeepApart,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Namesakes {
    pub suggestion: Suggestion,
    pub libraries: Vec<Place>,
}

pub trait Tidy<D: Db> {
    fn look(db: &D::Conn, active: &str, recorded: &[Recorded]) -> Result<Tidied, D::Failure>;
    fn namesakes(db: &D::Conn, active: &str, recorded: &[Recorded]) -> Result<Vec<Namesakes>, D::Failure>;
    fn shown_to(db: &D::Conn, library: &Place, readers: Vec<String>) -> Result<Option<Vec<String>>, D::Failure>;
    fn decide(db: &D::Conn, suggestion: &Suggestion, decision: Decision, now: i64) -> Result<(), D::Failure>;
    fn undo(db: &D::Conn, step: &str) -> Result<bool, D::Failure>;
}
