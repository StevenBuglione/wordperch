use std::collections::HashMap;
use wordperch_core::db::Db;
use wordperch_core::reading::kavita::{ProgressLocator, ReadPlace};

use super::query::View;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookState {
    pub status: &'static str,
    pub percent: i32,
    pub recency: i64,
    pub started_in: Option<String>,
    pub estimate: bool,
    pub words: Option<WordCount>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WordCount {
    pub whole: i32,
    pub left: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct LivePlace<'a> {
    pub connection: &'a str,
    pub place: &'a ProgressLocator,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located {
    pub place: ReadPlace,
    pub reach: i64,
    pub position: Position,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryProgress {
    pub library: String,
    pub percent: i32,
    pub finished: bool,
    pub at: i64,
    pub found: Option<Located>,
}

impl LibraryProgress {
    pub fn started_in(&self) -> Option<String> {
        (self.found.is_none() && !self.finished).then(|| self.library.clone())
    }

    pub fn estimate(&self) -> bool {
        self.found.is_some() && !self.finished
    }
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

impl Position {
    #[must_use]
    pub fn word_count(&self) -> Option<WordCount> {
        (self.words > 0).then_some(WordCount {
            whole: self.words,
            left: self.words_left,
        })
    }
}

pub type OrderedStates = (HashMap<String, BookState>, Vec<String>);

pub trait States<D: Db> {
    fn series_changed_at(db: &D::Conn, connection: &str, series: &str) -> Result<Option<String>, D::Error>;
    fn minutes_for(chars: i64) -> i32;
    fn section_words(db: &D::Conn, edition: &str) -> Result<Vec<SectionWords>, D::Error>;
    fn position(db: &D::Conn, edition: &str, href: Option<&str>, offset: i32) -> Result<Position, D::Error>;
    fn summaries(db: &D::Conn, principal: &str, books: &[String]) -> Result<HashMap<String, Summary>, D::Error>;
    fn library_progress(
        db: &D::Conn,
        principal: &str,
        book: &str,
        edition: Option<&str>,
        live: Option<LivePlace<'_>>,
        within: Option<&View>,
    ) -> Result<Option<LibraryProgress>, D::Error>;
    fn library_standing(
        db: &D::Conn,
        principal: &str,
        book: &str,
        edition: Option<&str>,
        within: Option<&View>,
    ) -> Result<Option<LibraryProgress>, D::Error>;
    fn only_chapter(db: &D::Conn, connection: &str, book: &str) -> Result<Option<String>, D::Error>;
    fn keep_only_chapter(db: &D::Conn, connection: &str, book: &str, chapter: &str) -> Result<(), D::Error>;
    fn keep_library_place(
        db: &D::Conn,
        principal: &str,
        book: &str,
        chapter: &str,
        live: LivePlace<'_>,
    ) -> Result<(), D::Error>;
    fn reading_states(
        db: &D::Conn,
        principal: &str,
        within: Option<&View>,
    ) -> Result<HashMap<String, BookState>, D::Error>;
    fn reading_state(
        db: &D::Conn,
        principal: &str,
        book: &str,
        within: Option<&View>,
    ) -> Result<Option<BookState>, D::Error>;
    fn opened(db: &D::Conn, principal: &str, within: Option<&View>) -> Result<Vec<(String, i64)>, D::Error>;
    fn started<S: std::hash::BuildHasher>(states: &HashMap<String, BookState, S>, order: &[String]) -> Vec<String>;
    fn reading_states_ordered(db: &D::Conn, principal: &str, within: Option<&View>) -> Result<OrderedStates, D::Error>;
}
