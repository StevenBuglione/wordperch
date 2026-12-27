use serde::Deserialize;
use serde::Serialize;
use wordperch_core::db::Db;
use wordperch_core::language::Language;

use crate::ReaderEdition;
use crate::inbox::told::chapter;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub book_id: String,
    pub href: String,
    pub start: i32,
    pub end: i32,
    pub quote: String,
    pub body: String,
    #[serde(default)]
    pub chapter: Option<i32>,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(default)]
    pub placement: Option<String>,
    #[serde(default = "first_revision")]
    pub revision: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Noted {
    pub book: String,
    pub notes: i64,
    pub updated_at: i64,
}

#[must_use]
pub fn only_a_number(title: &str) -> bool {
    let numeral = |c: char| c.is_numeric() || "ivxlcdmIVXLCDM".contains(c);
    let mark = |c: char| c.is_whitespace() || ".:)\u{2013}\u{2014}-".contains(c);
    title.chars().all(|c| numeral(c) || mark(c))
}

#[must_use]
pub fn called(number: Option<i32>, title: Option<&str>) -> Option<String> {
    called_in(Language::English, number, title)
}

#[must_use]
pub fn called_in(language: Language, number: Option<i32>, title: Option<&str>) -> Option<String> {
    let title = title.map(str::trim).filter(|title| !title.is_empty());
    match (number, title) {
        (Some(number), Some(title)) if only_a_number(title) => Some(chapter(number, language)),
        (_, Some(title)) => Some(title.to_owned()),
        (Some(number), None) => Some(chapter(number, language)),
        (None, None) => None,
    }
}

pub const fn first_revision() -> i32 {
    1
}

impl Note {
    pub fn stored(&self) -> serde_json::Value {
        let mut out = serde_json::Map::new();
        out.insert("id".into(), self.id.clone().into());
        out.insert("bookId".into(), self.book_id.clone().into());
        out.insert("href".into(), self.href.clone().into());
        out.insert("start".into(), self.start.into());
        out.insert("end".into(), self.end.into());
        out.insert("quote".into(), self.quote.clone().into());
        out.insert("body".into(), self.body.clone().into());
        if let Some(chapter) = self.chapter {
            out.insert("chapter".into(), chapter.into());
        }
        out.insert("createdAt".into(), self.created_at.into());
        out.insert("updatedAt".into(), self.updated_at.into());
        if let Some(placement) = &self.placement {
            out.insert("placement".into(), placement.clone().into());
        }
        if self.revision != 1 {
            out.insert("revision".into(), self.revision.into());
        }
        if let Some(author) = &self.author {
            out.insert("author".into(), author.clone().into());
        }
        serde_json::Value::Object(out)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Revision {
    pub revision: i32,
    pub body: String,
    pub quote: String,
    pub chapter: Option<i32>,
    pub reason: String,
    pub created_at: i64,
    pub current: bool,
    pub merged: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Revisions {
    pub revisions: Vec<Revision>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    pub href: String,
    pub start: i32,
    pub end: i32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    pub id: String,
    pub book_id: String,
    #[serde(skip)]
    pub edition: String,
    pub href: String,
    pub start: i32,
    pub end: i32,
    pub quote: String,
    pub body: String,
    pub chapter: Option<i32>,
    pub from_device: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub href: String,
    pub start: i32,
    pub end: i32,
    pub quote: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub chapter: Option<i32>,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(skip)]
    pub author: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Spot {
    pub href: String,
    pub start: i32,
    pub end: i32,
    pub text: String,
    pub chapter: Option<i32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Review {
    pub note: Note,
    pub spot: Option<Spot>,
}

pub trait Notes<D: Db> {
    fn one(db: &D::Conn, principal: &str, id: &str) -> Result<Option<(Note, String)>, D::Error>;
    fn noted_books(db: &D::Conn, principal: &str) -> Result<Vec<Noted>, D::Error>;
    fn for_book(db: &D::Conn, principal: &str, book: &str) -> Result<Vec<Note>, D::Error>;
    fn change(
        db: &D::Conn,
        principal: &str,
        id: &str,
        body: &str,
        now: i64,
        expected: Option<i32>,
    ) -> Result<Note, D::Failure>;
    fn delete(db: &D::Conn, principal: &str, id: &str, expected: Option<i32>) -> Result<(), D::Failure>;
    fn discard_draft(db: &D::Conn, principal: &str, id: &str) -> Result<(), D::Error>;
    fn revisions(db: &D::Conn, principal: &str, id: &str) -> Result<Revisions, D::Failure>;
    fn restore(
        db: &D::Conn,
        principal: &str,
        id: &str,
        revision: i32,
        expected: i32,
        now: i64,
    ) -> Result<Note, D::Failure>;
    fn book_of(db: &D::Conn, note: &str) -> Result<String, D::Failure>;
    fn chapter(db: &D::Conn, edition: &str, href: &str) -> Result<Option<i32>, D::Error>;
    fn place(
        db: &D::Conn,
        principal: &str,
        note: &str,
        edition: &str,
        spot: &Place,
        now: i64,
    ) -> Result<Note, D::Failure>;
    fn leave(db: &D::Conn, principal: &str, note: &str) -> Result<(), D::Failure>;
    fn drafts(db: &D::Conn, principal: &str) -> Result<Vec<Draft>, D::Error>;
    fn draft_book(db: &D::Conn, principal: &str, id: &str) -> Result<Option<String>, D::Error>;
    fn validate(input: &Input) -> Result<(), D::Failure>;
    fn section_length(db: &D::Conn, edition: &str, href: &str) -> Result<Option<usize>, D::Error>;
    fn edition_for(db: &D::Conn, principal: &str, book: &str) -> Result<Option<String>, D::Error>;
    fn insert(
        db: &D::Conn,
        principal: &str,
        book: &str,
        edition: &str,
        input: &Input,
        now: i64,
    ) -> Result<Note, D::Failure>;
    fn insert_quietly(
        db: &D::Conn,
        principal: &str,
        book: &str,
        edition: &str,
        input: &Input,
        now: i64,
    ) -> Result<Note, D::Failure>;
    fn save_draft(
        db: &D::Conn,
        at: ReaderEdition<'_>,
        input: &Input,
        device: Option<&str>,
        now: i64,
    ) -> Result<Draft, D::Failure>;
    fn reviews(db: &D::Conn, principal: &str, book: &str, edition: &str) -> Result<Vec<Review>, D::Error>;
}
