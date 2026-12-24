use std::collections::HashMap;
use wordperch_core::db::Db;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookState {
    pub status: &'static str,
    pub percent: i32,
    pub recency: i64,
}

#[derive(Debug, Clone)]
pub struct Summary {
    pub edition: String,
    pub author: Option<String>,
    pub href: Option<String>,
    pub percent: i32,
    pub checkpoint: bool,
    pub position: Position,
    pub recency: i64,
    pub offset: i32,
    pub saved_at: i64,
}

pub const CHAPTER_MIN_CHARS: i64 = 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionWords {
    pub href: String,
    pub length: i64,
    pub words: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    pub percent: i32,
    pub chapter: Option<i32>,
    pub chapters: i32,
    pub minutes_left: i32,
    pub minutes: i32,
    pub words_left: i32,
    pub words: i32,
    pub chapter_words_left: Option<i32>,
}

pub type OrderedStates = (HashMap<String, BookState>, Vec<String>);

pub trait States<D: Db> {
    fn series_changed_at(db: &D::Conn, connection: &str, series: &str) -> Result<Option<String>, D::Error>;
    fn minutes_for(chars: i64) -> i32;
    fn section_words(db: &D::Conn, edition: &str) -> Result<Vec<SectionWords>, D::Error>;
    fn position(db: &D::Conn, edition: &str, href: Option<&str>, offset: i32) -> Result<Position, D::Error>;
    fn summaries(db: &D::Conn, principal: &str, books: &[String]) -> Result<HashMap<String, Summary>, D::Error>;
    fn reading_states(db: &D::Conn, principal: &str, connection: &str) -> Result<HashMap<String, BookState>, D::Error>;
    fn opened(db: &D::Conn, principal: &str) -> Result<Vec<(String, i64)>, D::Error>;
    fn started<S: std::hash::BuildHasher>(states: &HashMap<String, BookState, S>, order: &[String]) -> Vec<String>;
    fn reading_states_ordered(db: &D::Conn, principal: &str, connection: &str) -> Result<OrderedStates, D::Error>;
}
