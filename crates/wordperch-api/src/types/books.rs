#![allow(
    unused_imports,
    clippy::wildcard_imports,
    reason = "each area uses the types of the others"
)]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::*;
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(
    description = "An answer drawn only from what the reader has read, here or in Kavita's reader, up to Chapter upTo"
)]
pub struct AskAnswer {
    pub question: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub book_title: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub up_to: Option<i64>,
    pub title: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub subtitle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub facts: Option<Vec<String>>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub because: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub moments_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub moments: Option<Vec<AskMoment>>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub note: Option<AskNote>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub chapters: Option<Vec<i64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub used_note: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub follow_ups: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub components: Option<Vec<String>>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub open_ui: Option<String>,
    #[wire(description = "True when the server's reading model wrote it; false when it is the book's passages alone")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub written: Option<bool>,
    #[wire(description = "Why nothing could be answered, in plain words")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub empty: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub parts: Option<Vec<AskPart>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AskMoment {
    pub chapter: i64,
    pub label: String,
    pub quote: String,
    pub href: String,
    pub start: i64,
    pub end: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AskNote {
    #[serde(default)]
    #[wire(optional, nullable)]
    pub chapter: Option<i64>,
    pub body: String,
    pub quote: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AskPart {
    pub id: String,
    #[wire(description = "table, glossary, chart, chapters, notes or quiz; an unknown kind shows as text")]
    pub kind: String,
    pub title: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub caption: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub columns: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub rows: Option<Vec<Vec<String>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub tabs: Option<Vec<AskTab>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub bars: Option<Vec<AskPartBarsItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub notes: Option<Vec<AskNote>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub quiz: Option<Vec<AskPartQuizItem>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(inline)]
pub struct AskPartBarsItem {
    pub label: String,
    pub value: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(inline)]
pub struct AskPartQuizItem {
    pub question: String,
    pub choices: Vec<String>,
    pub answer: i64,
    pub explain: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AskRequest {
    #[serde(default)]
    #[wire(optional, nullable)]
    pub choice: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable, format = "uuid")]
    pub operation_id: Option<String>,
    #[wire(min_length = 2, max_length = 300)]
    pub question: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub note_id: Option<String>,
    #[wire(description = "The question before this one, for a follow-up")]
    #[serde(default)]
    #[wire(optional, nullable, max_length = 300)]
    pub previous: Option<String>,
    #[wire(
        description = "The model picked in the chat for this answer (#241), on an account that lets the reader pick one."
    )]
    #[serde(default)]
    #[wire(optional, nullable, max_length = 200)]
    pub model: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AskTab {
    pub name: String,
    pub entries: Vec<AskTabEntriesItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(inline)]
pub struct AskTabEntriesItem {
    pub term: String,
    pub detail: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub chapter: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct BookAbout {
    #[serde(default)]
    #[wire(optional, nullable)]
    pub summary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub genres: Option<Vec<String>>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub year: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub writers: Option<Vec<String>>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub language: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub isbn: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub pages: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub words: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct BookDetail {
    pub book: HomeBook,
    pub can_read: bool,
    pub sections: Vec<SectionInfo>,
    pub enrichments: Vec<BookEnrichment>,
    pub notes: Vec<HomeNote>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub about: Option<BookAbout>,
    #[wire(description = "The series the book is part of, when it holds several books, with each of them.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub series: Option<BookSeries>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct BookEnrichment {
    pub field_key: String,
    pub title: String,
    pub category: String,
    pub value_text: String,
    pub quote: String,
    pub quote_href: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(description = "Lending for one book as the reader sees it (#100).")]
pub struct BookLoans {
    #[wire(description = "The owner's switch for the household")]
    pub enabled: bool,
    #[wire(description = "The reader's own loan of the book")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub borrowed: Option<BorrowedLoan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "[]")]
    pub lent: Option<Vec<LentLoan>>,
    #[wire(description = "Household readers the book may be lent to")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "[]")]
    pub candidates: Option<Vec<LoanCandidate>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct BookSeries {
    pub id: ProviderId,
    pub name: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub number: Option<f64>,
    pub books: Vec<ShelfBook>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "The reader's first catalog sync, while it runs: series read so far of all.")]
pub struct CatalogProgress {
    #[wire(minimum = 0)]
    pub done: i64,
    #[wire(minimum = 0)]
    pub total: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct Challenge {
    pub kind: String,
    pub prompt: String,
    pub options: Vec<String>,
    pub correct: Vec<i64>,
    pub source: i64,
    pub why: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub ai: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ChapterDebrief {
    pub chapter: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub moments: Option<Vec<DebriefMoment>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub met: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub notes: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DebriefMoment {
    pub kind: String,
    pub title: String,
    pub quote: String,
    pub href: String,
    pub start: i64,
    pub end: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub names: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LendInput {
    #[wire(min_length = 1, max_length = 64)]
    pub borrower: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(description = "A loan as the lender sees it: who has the book and until when, nothing of their reading (#100).")]
pub struct LentLoan {
    #[wire(min_length = 36, max_length = 36)]
    pub id: String,
    pub borrower: String,
    #[wire(format = "int64")]
    pub due_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LoanCandidate {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NextIssue {
    #[wire(description = "The issue to read next, or null at the end of the series.")]
    pub book: Option<ShelfBook>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        schema = r#"{"type": "array", "items": {"type": "integer", "minimum": 1}, "description": "Whole issue numbers between this issue and the next that the reader's library lacks (#136)."}"#
    )]
    pub skipped: Option<Vec<i64>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NoteReview {
    pub note: ReaderNote,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub spot: Option<NoteSpot>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NoteReviews {
    pub reviews: Vec<NoteReview>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NoteSpot {
    pub href: String,
    pub start: i64,
    pub end: i64,
    pub text: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub chapter: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreparedStudy {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub supports_saving: Option<bool>,
    pub operation_id: String,
    pub preparation_id: String,
    pub expires_at: i64,
    pub task: String,
    pub recipient: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub model: Option<String>,
    pub destination: String,
    pub billing: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub through_chapter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub excerpts: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub includes_note_body: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub needs: Option<Vec<String>>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub preview: Option<StudyPage>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub model_id: Option<String>,
    #[wire(description = "Attribution for a cache hit with no new inference.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub cached_model: Option<TrialChoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub comparison_allowed: Option<bool>,
    #[wire(
        description = "Completed operation for the same session, book, recipe and passages. Requires an explicit second model."
    )]
    #[serde(default)]
    #[wire(optional, nullable, format = "uuid")]
    pub compare_to: Option<String>,
    #[wire(
        description = "What a comparison on the reader's own account may cost them, shown before anything is sent (#67)."
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub cost: Option<StudyCost>,
    #[wire(
        description = "Only for a comparison the reader pays for. The run carries it back once they confirmed its cost; without it nothing is sent (#67)."
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub confirmation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderBookmark {
    pub id: String,
    pub book_id: String,
    pub href: String,
    #[wire(minimum = 0)]
    pub offset: i64,
    #[wire(description = "The words the marked place starts with")]
    pub excerpt: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub chapter: Option<i64>,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReaderBookmarkInput {
    #[wire(min_length = 1, max_length = 1024)]
    pub href: String,
    #[wire(
        description = "Where in the chapter's text. On a scanned PDF's page (pdf-page-NNNN), which has no text, how far down the page in ten-thousandths, 0 to 10000 (#124)."
    )]
    #[wire(minimum = 0)]
    pub offset: i64,
    #[wire(min_length = 1, max_length = 400)]
    pub excerpt: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderBookmarks {
    pub bookmarks: Vec<ReaderBookmark>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderNote {
    pub id: String,
    pub book_id: String,
    pub href: String,
    #[wire(minimum = 0)]
    pub start: i64,
    #[wire(minimum = 1)]
    pub end: i64,
    pub quote: String,
    pub body: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub chapter: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub placement: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub revision: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReaderNoteInput {
    #[wire(min_length = 1, max_length = 1024)]
    pub href: String,
    #[wire(minimum = 0)]
    pub start: i64,
    #[wire(minimum = 1)]
    pub end: i64,
    #[wire(min_length = 1, max_length = 4000)]
    pub quote: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 8000)]
    pub body: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub chapter: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderNotes {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub forms: Option<BTreeMap<String, Vec<String>>>,
    pub notes: Vec<ReaderNote>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingCopy {
    #[wire(format = "uuid")]
    pub edition_id: String,
    pub title: String,
    pub source_sha256: String,
    pub text_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        schema = r#"{"type": ["string", "null"], "enum": ["pdf", "pdf-scan", "comic", null], "description": "A PDF's pages can be read in their original layout; a scan only that way. A comic or manga is read page by page (#125)."}"#
    )]
    pub layout: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        schema = r#"{"type": ["string", "null"], "enum": ["another_edition", null], "description": "The reader's place was in another edition of this book and its text isn't in this one word for word: it opens at the section with the same title, else at the start, and the reader is told \"Your place was in another edition\" (#188)."}"#
    )]
    pub place_notice: Option<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingReach {
    #[serde(default)]
    #[wire(optional, nullable)]
    pub href: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub offset: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub done: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct RecapBoundary {
    #[wire(minimum = 1)]
    pub from: i64,
    #[wire(minimum = 1)]
    pub to: i64,
    #[wire(description = "The closing chapter's own title, when its heading has one.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "What a recap may cover, from the reader's own completions. No model is asked.")]
pub struct RecapScopes {
    #[wire(description = "The confirmed chapter. Null when nothing is confirmed yet.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub up_to: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub current: Option<RecapBoundary>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub since: Option<RecapBoundary>,
    #[wire(description = "People named at least twice so far, most often first.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_items = 8)]
    pub people: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SavedParagraph {
    pub note_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SectionInfo {
    pub href: String,
    pub index: i64,
    pub length: i64,
    #[serde(default)]
    #[wire(optional, nullable, minimum = 1)]
    pub chapter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub minutes: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub notes: Option<i64>,
    #[wire(description = "Words in the section, for time at the reader's Reading speed")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub words: Option<i64>,
    #[wire(description = "Completed with Complete chapter, at its end in playback, or read through")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub completed: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct Shelf {
    pub libraries: Vec<String>,
    pub books: Vec<ShelfBook>,
    pub next_cursor: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable, minimum = 0)]
    pub total: Option<i64>,
    #[wire(description = "How many books are in each reading state, on a list's first page.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub counts: Option<ShelfCounts>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub syncing: Option<CatalogProgress>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ShelfBook {
    #[wire(format = "uuid")]
    pub id: String,
    pub title: String,
    pub library: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0, maximum = 100)]
    pub progress_percent: Option<i64>,
    #[wire(description = "The Kavita series the book belongs to, when the series holds more than one book.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub series: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub series_id: Option<ProviderId>,
    #[wire(description = "The book's number in its series.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub number: Option<f64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub year: Option<i64>,
    #[wire(description = "From reading here, or the reader's progress in Kavita's own reader.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub status: Option<ShelfBookStatus>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ShelfBookStatus {
    #[serde(rename = "unread")]
    Unread,
    #[serde(rename = "reading")]
    Reading,
    #[serde(rename = "finished")]
    Finished,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ShelfCounts {
    #[wire(minimum = 0)]
    pub all: i64,
    #[wire(minimum = 0)]
    pub reading: i64,
    #[wire(minimum = 0)]
    pub unread: i64,
    #[wire(minimum = 0)]
    pub finished: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct StudyBlock {
    pub kind: String,
    pub sources: Vec<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub ai: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(description = "What a comparison on the reader's own account may cost, in millionths of currency (#67).")]
pub struct StudyCost {
    #[serde(default)]
    #[wire(optional, nullable)]
    pub currency: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable, minimum = 0)]
    pub estimate: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, exclusive_minimum = 0)]
    pub ceiling: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub free: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct StudyPage {
    pub mode: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub up_to: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub chapter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub sources: Option<Vec<StudySource>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub blocks: Option<Vec<StudyBlock>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub questions: Option<Vec<Challenge>>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub session: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub results: Option<Vec<bool>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub record: Option<StudyRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub preparing: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub cached: Option<bool>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub message: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub requested: Option<i64>,
    #[wire(description = "The first chapter a scoped recap covers. Every source lies at or after it.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub from: Option<i64>,
    #[wire(description = "The person a recap follows. Every source quote names them.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub person: Option<String>,
    #[wire(
        description = "Generated recap lines left out because no cited passage supports them. Their text is never sent."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0, default = "0")]
    pub withheld: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct StudyRecord {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub complete: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub correct: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub attempts: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub weak: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub recent: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub pending: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub total: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(
    description = "Study only confirmed reading. For grade send session, index and numeric picks. Free text stays on the client. A new quiz replaces an active one only with restart."
)]
pub struct StudyRequest {
    #[serde(default)]
    #[wire(optional, nullable)]
    pub choice: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable, format = "uuid")]
    pub operation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, schema = r#"{"enum": ["explain", "recap", "quiz", "grade", "progress"]}"#)]
    pub mode: Option<serde_json::Value>,
    #[serde(default)]
    #[wire(optional, nullable, minimum = 1)]
    pub chapter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, schema = r#"{"enum": ["quick", "standard", "deep"]}"#)]
    pub depth: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 1, maximum = 10)]
    pub count: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub note_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        schema = r#"{"enum": ["meaning", "simple", "context", "people", "reason", "analogy", "terms"]}"#
    )]
    pub lens: Option<serde_json::Value>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub session: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub index: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_items = 8)]
    pub picks: Option<Vec<i64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub restart: Option<bool>,
    #[wire(
        description = "Resume the existing authorized quiz only. Requires quiz mode, source choice, no restart, chapter, note or comparison. A missing round returns a conflict without generating questions."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub resume_only: Option<bool>,
    #[wire(
        description = "Completed operation for the same session, book, recipe and passages. Requires an explicit second model."
    )]
    #[serde(default)]
    #[wire(optional, nullable, format = "uuid")]
    pub compare_to: Option<String>,
    #[wire(
        description = "Recap only, without chapter or note: the first chapter to cover, up to the confirmed position. A value past that position returns the source view with no passages."
    )]
    #[serde(default)]
    #[wire(optional, nullable, minimum = 1)]
    pub from: Option<i64>,
    #[wire(
        description = "Recap only, without chapter or note: keep passages that name this person as a whole word, in the book's order."
    )]
    #[serde(default)]
    #[wire(optional, nullable, max_length = 64)]
    pub person: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StudyRun {
    pub operation_id: String,
    pub preparation_id: String,
    #[wire(
        description = "The prepared comparison's confirmation, sent only after the reader confirmed its cost (#67)."
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub confirmation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StudySave {
    #[wire(format = "uuid")]
    pub operation_id: String,
    #[wire(minimum = 0, maximum = 35)]
    pub block: i64,
    pub format: StudySaveFormat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum StudySaveFormat {
    #[serde(rename = "note")]
    Note,
    #[serde(rename = "card")]
    Card,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct StudySource {
    pub chapter: i64,
    pub href: String,
    pub start: i64,
    pub end: i64,
    pub quote: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub names: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub highlighted: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub plugin: String,
    pub source: String,
    pub fields: SuggestionFields,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SuggestionFields {
    pub reference: String,
    pub title: Option<String>,
    pub authors: Vec<String>,
    pub description: Option<String>,
    pub first_published_year: Option<i64>,
    pub subjects: Vec<String>,
    pub isbn13: Option<String>,
    pub page_count: Option<i64>,
    pub link: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct Suggestions {
    pub suggestions: Vec<Suggestion>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct TrialChoice {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "Half-open UTF-16 offsets in the original resource, verified inside confirmed reading progress.")]
pub struct WordLocation {
    pub edition: String,
    pub href: String,
    #[wire(minimum = 0)]
    pub start: i64,
    #[wire(minimum = 1)]
    pub end: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct WordLookup {
    pub word: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub part_of_speech: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub definition: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub defined_by: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub define_reason: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub translate_to: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub translation: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub sentence_translation: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub translate_reason: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub up_to: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub count: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub first_chapter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub moments: Option<Vec<WordMoment>>,
    #[wire(
        description = "Defining or translating needs an AI account the reader hasn't connected or chosen for Word (#207); the sheet links to connecting one."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub needs_account: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct WordMoment {
    pub chapter: i64,
    pub quote: String,
    pub href: String,
    pub start: i64,
    pub end: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct WordRequest {
    #[wire(description = "New readers supply a location and operationId and omit sentence.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub location: Option<WordLocation>,
    #[serde(default)]
    #[wire(optional, nullable, format = "uuid")]
    pub operation_id: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub choice: Option<String>,
    pub word: String,
    #[wire(description = "Legacy sentence hint. A model receives only text matched to the reader’s confirmed source.")]
    #[serde(default)]
    #[wire(optional, nullable, deprecated)]
    pub sentence: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub translate_to: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub define: Option<bool>,
    #[wire(
        description = "The model picked in the chat for this lookup (#241), on an account that lets the reader pick one."
    )]
    #[serde(default)]
    #[wire(optional, nullable, max_length = 200)]
    pub model: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct XrayDescription {
    pub name: String,
    pub offer: XrayOffer,
    #[wire(format = "uuid")]
    pub operation_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct XrayEntry {
    pub name: String,
    pub kind: XrayEntryKind,
    pub mentions: i64,
    pub total: i64,
    pub first_chapter: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum XrayEntryKind {
    #[serde(rename = "person")]
    Person,
    #[serde(rename = "place")]
    Place,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct XrayIndex {
    #[serde(default)]
    #[wire(optional, nullable)]
    pub up_to: Option<i64>,
    pub scope: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub chapter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub entries: Option<Vec<XrayEntry>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub behind: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct XrayLink {
    pub name: String,
    pub together: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct XrayMoment {
    pub chapter: i64,
    pub quote: String,
    pub href: String,
    pub start: i64,
    pub end: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct XrayOffer {
    pub model: String,
    #[wire(description = "Opaque proof of the current session, book, reading scope and granted profile.")]
    pub proof: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct XrayPerson {
    pub name: String,
    pub kind: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub up_to: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub total: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub first_chapter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub chapters: Option<Vec<i64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub connections: Option<Vec<XrayLink>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub moments: Option<Vec<XrayMoment>>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub offer: Option<XrayOffer>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub about: Option<AskAnswer>,
}
