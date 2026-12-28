use crate::catalog::states::{LibraryProgress, Located};
use crate::catalog::sync::Arriving;
use crate::notebook::Entry;
use crate::recordings::Recording;
use serde::Serialize;
use std::collections::HashMap;
use wordperch_core::db::Db;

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

#[derive(Debug, Clone, PartialEq, Eq)]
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Loan {
    pub id: String,
    pub lender: String,
    pub due_at: i64,
    pub can_renew: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Book {
    pub id: String,
    pub title: String,
    pub library: String,
    pub author: Option<String>,
    pub edition_id: Option<String>,
    pub section_href: Option<String>,
    pub progress_percent: i32,
    pub cover_path: String,
    pub chapter: Option<i32>,
    pub chapters: Option<i32>,
    pub minutes_left: Option<i32>,
    pub minutes: Option<i32>,
    pub words_left: Option<i32>,
    pub words: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chapter_words_left: Option<i32>,
    pub loan: Option<Loan>,
    pub note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rating: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_read_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover_state: Option<&'static str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub authors: Vec<Writer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_published: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recording: Option<Recording>,
    #[serde(skip)]
    pub offset: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chapter_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_in: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub estimate: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub returning: Option<Returning>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Returning {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_read_at: Option<i64>,
    pub minutes_read: i64,
    pub again: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stopped: Option<Stopped>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sentence: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Stopped {
    pub href: String,
    pub offset: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chapter: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Writer {
    pub id: serde_json::Value,
    pub name: String,
}

impl Book {
    pub fn cinema(id: &str, title: &str, library: &str, summary: Option<&Summary>, cover_path: String) -> Self {
        let p = summary.map(|s| s.position);
        Self {
            id: id.to_owned(),
            title: title.to_owned(),
            library: library.to_owned(),
            author: summary.and_then(|s| s.author.clone()),
            edition_id: summary.map(|s| s.edition.clone()),
            section_href: summary.and_then(|s| s.href.clone()),
            progress_percent: summary.map_or(0, |s| s.percent),
            cover_path,
            chapter: p.and_then(|p| p.chapter),
            chapters: p.map(|p| p.chapters),
            minutes_left: p.map(|p| p.minutes_left),
            minutes: p.map(|p| p.minutes),
            words_left: p.filter(|p| p.words > 0).map(|p| p.words_left),
            words: p.map(|p| p.words),
            chapter_words_left: p.and_then(|p| p.chapter_words_left),
            loan: None,
            note: None,
            rating: None,
            finished_at: None,
            last_read_at: None,
            cover_state: None,
            authors: Vec::new(),
            first_published: None,
            recording: None,
            offset: summary.map_or(0, |s| s.offset),
            chapter_title: None,
            returning: None,
            started_in: None,
            estimate: false,
        }
    }

    #[must_use]
    pub fn recorded(self, recording: Recording) -> Self {
        let heard = recording.alone || recording.latest;
        Self {
            progress_percent: if heard {
                recording.percent.unwrap_or(0)
            } else {
                self.progress_percent
            },
            recording: Some(recording),
            ..self
        }
    }

    #[must_use]
    pub fn from_library(self, progress: LibraryProgress) -> Self {
        let known = Self {
            progress_percent: progress.percent,
            started_in: progress.started_in(),
            estimate: progress.estimate(),
            ..self
        };
        let Some(Located {
            place, position: at, ..
        }) = progress.found
        else {
            return known;
        };
        Self {
            section_href: Some(place.href),
            offset: place.offset,
            chapter: at.chapter,
            chapters: Some(at.chapters),
            minutes_left: Some(at.minutes_left),
            minutes: Some(at.minutes),
            words_left: (at.words > 0).then_some(at.words_left),
            words: Some(at.words),
            chapter_words_left: at.chapter_words_left,
            ..known
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CatchUp {
    pub kind: &'static str,
    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Passage {
    pub text: String,
    pub chapter: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shelf {
    pub id: &'static str,
    pub title: String,
    pub why: Option<String>,
    pub theme: Option<String>,
    pub accent: Option<String>,
    pub lead: bool,
    pub books: Vec<Book>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BroughtBack {
    pub id: String,
    pub quote: String,
    pub book_id: String,
    pub book_title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chapter: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub href: Option<String>,
    #[serde(skip)]
    pub edition: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chapter_title: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(clippy::struct_excessive_bools, reason = "the wire format's own fields")]
pub struct Home {
    pub device_name: Option<String>,
    pub reader_name: String,
    pub can_read: bool,
    pub featured: Option<Book>,
    pub books: Vec<Book>,
    pub notes: Vec<Entry>,
    pub presentation: Option<()>,
    pub reading: Vec<Book>,
    pub up_next: Vec<Book>,
    pub catch_up: Vec<CatchUp>,
    pub passage: Option<Passage>,
    pub shelves: Vec<Shelf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub highlight: Option<BroughtBack>,
    pub library_offline: bool,
    pub no_library: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arriving: Option<Arriving>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub arriving_from: Vec<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub silent_for_a_while: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub link_again: Vec<String>,
}

impl Home {
    pub fn each_book(&mut self) -> impl Iterator<Item = &mut Book> {
        self.featured
            .iter_mut()
            .chain(&mut self.books)
            .chain(&mut self.reading)
            .chain(&mut self.up_next)
            .chain(self.shelves.iter_mut().flat_map(|shelf| &mut shelf.books))
    }
}

pub trait Cinema<D: Db> {
    fn position(db: &D::Conn, edition: &str, href: Option<&str>, offset: i32) -> Result<Position, D::Error>;
    fn summaries(db: &D::Conn, principal: &str, books: &[String]) -> Result<HashMap<String, Summary>, D::Error>;
    fn passage_at(db: &D::Conn, edition: &str, href: &str, offset: i32) -> Result<Option<String>, D::Error>;
    fn clip(text: &str, max: usize) -> String;
}
