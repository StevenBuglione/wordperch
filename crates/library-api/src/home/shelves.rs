use super::date::Date;
use std::collections::HashMap;
use wordperch_core::db::Db;
use wordperch_core::language::Language;

pub const DEFAULT_WPM: i64 = 250;

#[derive(Debug, Clone, PartialEq)]
pub struct Book {
    pub id: String,
    pub series: String,
    pub series_books: i64,
    pub position: i64,
    pub words: i64,
    pub writers: Vec<String>,
    pub genres: Vec<String>,
    pub title: String,
    pub number: Option<f64>,
    pub gathered: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct History {
    pub finished: Vec<String>,
    pub started: Vec<String>,
    pub touched: HashMap<String, i64>,
    pub taken: Vec<String>,
    pub last_finished: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Theme {
    pub theme: String,
    pub title: String,
    pub why: String,
    pub accent: String,
    pub books: Vec<String>,
    pub lead: bool,
    pub pinned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: &'static str,
    pub title: String,
    pub books: Vec<String>,
    pub why: String,
    pub theme: Option<String>,
    pub accent: Option<String>,
    pub lead: bool,
    pub notes: Vec<(String, String)>,
}

impl Row {
    pub fn plain(id: &'static str, title: impl Into<String>, books: Vec<String>, why: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
            books,
            why: why.into(),
            theme: None,
            accent: None,
            lead: false,
            notes: Vec::new(),
        }
    }
}

#[derive(Debug)]
pub struct Ask<'a> {
    pub reader: &'a str,
    pub day: Date,
    pub now: i64,
    pub wpm: i64,
    pub books: &'a [Book],
    pub history: &'a History,
    pub themes: &'a [Theme],
    pub missing_notes: bool,
    pub language: Language,
}

pub trait Shelves<D: Db> {
    fn curate(ask: &Ask<'_>) -> Vec<Row>;
}
