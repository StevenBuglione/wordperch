use crate::automations::Outcome;
use crate::automations::Record;
use serde::Serialize;
use std::path::Path;
use std::path::PathBuf;
use wordperch_core::db::Db;
use wordperch_core::language::Language;

pub const QUOTE_CHARS: usize = 1000;

pub const NOTE_CHARS: usize = 4000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub id: String,
    pub kind: String,
    pub at: i64,
    pub book: Book,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chapter: Option<Chapter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub highlight: Option<Highlight>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quiz: Option<Quiz>,
    pub text_withheld: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Book {
    pub id: String,
    pub title: String,
    pub authors: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Chapter {
    pub href: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Highlight {
    pub id: String,
    pub quote: String,
    pub note: String,
    pub href: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chapter: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chapter_name: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Quiz {
    pub correct: i32,
    pub total: i32,
}

#[derive(Debug, Clone)]
pub struct Note {
    pub quote: String,
    pub body: String,
    pub chapter: Option<String>,
}

pub trait Targets<D: Db> {
    fn sample(kind: &str, now: i64, language: Language) -> Result<Event, D::Failure>;
    fn cap(text: &str, limit: usize) -> String;
    fn webhook(
        record: &Record,
        event: &Event,
        secret: impl FnOnce() -> Option<String> + Send,
        allow_private: bool,
        now: i64,
    ) -> impl ::core::future::Future<Output = Result<Outcome, &'static str>> + Send;
    fn readwise(
        event: &Event,
        token: impl FnOnce() -> Option<String> + Send,
        base: &str,
    ) -> impl ::core::future::Future<Output = Outcome> + Send;
    fn readwise_test(
        token: impl FnOnce() -> Option<String> + Send,
        base: &str,
    ) -> impl ::core::future::Future<Output = Outcome> + Send;
    fn markdown_folder(root: Option<&Path>, record: &Record) -> Option<PathBuf>;
    fn lists_notes(record: &Record) -> bool;
    fn chosen_notes(record: &Record, notes: Vec<Note>) -> Vec<Note>;
    fn write_markdown(
        folder: &Path,
        event: &Event,
        notes: &[Note],
        finished: Option<i64>,
        now: i64,
    ) -> std::io::Result<Outcome>;
    fn markdown_test(folder: Option<PathBuf>) -> Outcome;
}
