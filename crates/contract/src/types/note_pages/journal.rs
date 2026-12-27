use serde::{Deserialize, Serialize};

use super::NotePageCard;
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "What the Notes tab opens with.")]
pub struct NotebookHome {
    #[wire(description = "Up to 12 pages, the most recently changed first.")]
    pub recent: Vec<NotePageCard>,
    #[wire(description = "A journal for each book with a page, highlight or note, newest first, up to 100.")]
    pub books: Vec<NotebookBook>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub worth_knowing: Option<NotebookInsight>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Why notes that are waiting to be written aren't yet: daily after six times in a day, plan when the AI account is near its limit or refused. They are written later."
    )]
    pub resting: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NotebookBook {
    pub book: String,
    pub title: String,
    pub pages: i64,
    #[wire(description = "Highlights and notes, filed or not.")]
    pub notes: i64,
    #[wire(format = "int64")]
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "One thing worth knowing, found the last time the notes were tidied. Undoing that takes it away.")]
pub struct NotebookInsight {
    pub text: String,
    pub change: String,
    #[wire(description = "The page it is about.")]
    pub page: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[wire(
        optional,
        description = "These are the first notes WordPerch wrote for this reader, so the app says once who wrote them and where to turn it off."
    )]
    pub first: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct BookJournal {
    pub book: String,
    pub title: String,
    #[wire(description = "Up to 60, the most recently changed first. List the rest with book.")]
    pub pages: Vec<NotePageCard>,
    pub page_count: i64,
    #[wire(description = "Up to 60 prompt blocks without an answer.")]
    pub questions: Vec<NoteQuestion>,
    #[wire(description = "Up to 60 highlights, notes and questions no page has used yet, newest first.")]
    pub scraps: Vec<NoteScrap>,
    pub scrap_count: i64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[wire(
        optional,
        description = "Where the chapters without a number stand that these pages, questions and scraps name. Absent when they name none."
    )]
    pub unnumbered: Vec<NoteUnnumbered>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Send it back as before for older scraps; absent when these are the last."
    )]
    pub next: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "True when the reader has finished the book and can ask for what they kept to be put on one page. Absent otherwise."
    )]
    pub can_make_one_page: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NoteUnnumbered {
    #[wire(description = "The chapter's name in the book's own table of contents.")]
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The number of the last numbered chapter before it. Absent when it comes before them all."
    )]
    pub after: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OnePageRequest {
    #[wire(description = "A new UUID, used as the task's id. Sending it twice gives the same task.")]
    pub operation_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NoteQuestion {
    pub page: String,
    pub title: String,
    pub block: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The earliest chapter the question was made from, otherwise its page's. Absent when neither has one."
    )]
    pub chapter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "That chapter's name, as in NotePageCard.")]
    pub chapter_title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NoteScrap {
    #[wire(description = "The highlight's or note's id, or the message's for a question.")]
    pub id: String,
    #[wire(description = "highlight, note or question.")]
    pub kind: String,
    #[wire(description = "The words of the book; empty for a question.")]
    pub quote: String,
    #[wire(description = "What the reader wrote or asked; empty for a highlight.")]
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The number the book prints for this chapter. Left out where it prints none."
    )]
    pub chapter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The chapter's name in the book's own table of contents, with or without a number."
    )]
    pub chapter_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub href: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub start: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub end: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "With question: the chat it was asked in.")]
    pub thread: Option<String>,
    #[wire(format = "int64", description = "In milliseconds.")]
    pub created_at: i64,
}
