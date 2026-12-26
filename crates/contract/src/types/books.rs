mod annotations;
mod ask;
pub(super) mod catch_up;
pub(super) mod chapter_question;
mod printed;
mod shelf_counts;
mod study;
pub(super) mod test_me;
mod words;
mod xray;

pub use annotations::{
    NoteReview, NoteReviews, NoteSpot, ReaderBookmark, ReaderBookmarkInput, ReaderBookmarks, ReaderNote,
    ReaderNoteInput, ReaderNotes, SavedParagraph,
};
pub use ask::{
    AskAnswer, AskMoment, AskNote, AskPart, AskPartBarsItem, AskPartQuizItem, AskRequest, AskTab, AskTabEntriesItem,
};
pub use catch_up::{
    BookCatchUp, CatchUpAsk, CatchUpChapter, CatchUpLine, CatchUpPerson, CatchUpPlace, CatchUpPlain, CatchUpRemark,
    CatchUpState, CatchUpTold,
};
pub use chapter_question::{
    ChapterQuestion, ChapterQuestionAnswer, ChapterQuestionBack, ChapterQuestionShown, ChapterQuestions,
};
pub use printed::PrintedStart;
pub use shelf_counts::ShelfCounts;
pub use study::{
    Challenge, ChapterDebrief, DebriefMoment, PreparedStudy, RecapBoundary, RecapScopes, StudyBlock, StudyCost,
    StudyPage, StudyRecord, StudyRequest, StudyRun, StudySave, StudySaveFormat, StudySource, TrialChoice,
};
pub use test_me::{
    TestChapter, TestChoice, TestJudge, TestJudged, TestJudging, TestKind, TestQuestion, TestRound, TestSpan,
};
pub use words::{WordLocation, WordLookup, WordMoment, WordRequest};
pub use xray::{
    ChapterPeople, ChapterPeopleState, ChapterPerson, XrayDescription, XrayEntry, XrayEntryKind, XrayIndex, XrayLink,
    XrayMoment, XrayOffer, XrayPerson,
};

use serde::{Deserialize, Serialize};

use super::{BookRecording, BorrowedLoan, HomeBook, HomeNote, ProviderId};
use crate::wire::Wire;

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
pub struct BookAuthor {
    pub id: ProviderId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct BookDetail {
    pub book: HomeBook,
    pub can_read: bool,
    pub sections: Vec<SectionInfo>,
    #[wire(
        description = "The book's own table of contents, in its order. Absent when the book has none with usable names."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub contents: Option<Vec<ContentsEntry>>,
    #[wire(
        description = "Where each chapter the book prints begins, in order. When two listed ones begin in one file, count these and not the sections. Absent when they aren't known yet."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub printed_chapters: Option<Vec<PrintedStart>>,
    pub enrichments: Vec<BookEnrichment>,
    pub notes: Vec<HomeNote>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub about: Option<BookAbout>,
    #[wire(description = "The series the book is part of, when it holds several books, with each of them.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub series: Option<BookSeries>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[wire(
        optional,
        description = "Someone added this book and shared it, so an admin can remove it from the library. Only an admin is told."
    )]
    pub shared: bool,
    #[wire(description = "The cover someone chose for the book, and what is beneath it. Absent on a display.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub own_cover: Option<BookOwnCover>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct BookOwnCover {
    #[wire(
        description = "Names the chosen picture and changes with it, so that a kept one can be fetched again. Absent while the library's own or a drawn cover shows."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub version: Option<String>,
    #[wire(
        optional,
        description = "Someone chose the cover the app draws, although there is a picture. Left out otherwise."
    )]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub drawn: bool,
    #[wire(
        optional,
        description = "This reader chose the picture or the drawn cover. Left out for anyone else's."
    )]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub you: bool,
    #[wire(description = "This reader may choose another cover, or take the chosen one back.")]
    pub editable: bool,
    #[wire(description = "The cover the book has without the chosen one.")]
    pub found: BookFoundCover,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct BookFoundCover {
    pub kind: BookFoundCoverKind,
    #[wire(
        optional,
        description = "What the library is called here. Only for a cover from a connected library."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum BookFoundCoverKind {
    File,
    Library,
    Source,
    None,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(description = "Why some of the reader's books may be missing for now.")]
pub enum Arriving {
    #[wire(description = "Its books are on their way.")]
    #[serde(rename = "loading")]
    Loading,
    #[wire(description = "It didn't answer in time. The server asks again when the reader looks again.")]
    #[serde(rename = "slow")]
    Slow,
    #[wire(description = "It answered with something the server can't use.")]
    #[serde(rename = "failed")]
    Failed,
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
#[wire(description = "A book that stands for its author, series, shelf or genre: enough to draw its cover.")]
pub struct CoverBook {
    #[wire(format = "uuid")]
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub author: Option<String>,
    pub status: ShelfBookStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 1, maximum = 100)]
    pub progress_percent: Option<i64>,
    #[wire(
        description = "Left out while the library's cover is fine or unchecked. none: there is no cover file. replaced: the file is a printed page, a blank sheet or a picture shared by unrelated books, so a cover is drawn instead. original: it would be replaced, but this reader chose the file."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub cover_state: Option<CoverState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CoverChoice {
    #[wire(description = "Whether this reader sees the library's own cover although the check would replace it")]
    pub original: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum CoverState {
    #[serde(rename = "none")]
    None,
    #[serde(rename = "replaced")]
    Replaced,
    #[serde(rename = "original")]
    Original,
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
    #[wire(
        description = "The section's name in the book's own table of contents. Absent when the book doesn't name it."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 200)]
    pub title: Option<String>,
    #[wire(description = "How deep the name is in the book's table of contents, 0 at the top.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0, maximum = 2)]
    pub depth: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ContentsEntry {
    #[wire(max_length = 200)]
    pub title: String,
    #[wire(
        description = "0 at the top, 1 and 2 inside another entry.",
        minimum = 0,
        maximum = 2
    )]
    pub depth: i64,
    #[wire(description = "The section the entry leads to.")]
    pub href: String,
    #[wire(
        description = "Where the entry begins in the section's text, in UTF-16 units.",
        minimum = 0
    )]
    pub offset: i64,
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
    #[wire(
        description = "Set while a library of the reader's hasn't sent all its books yet or isn't answering, so an empty list isn't an empty library."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub arriving: Option<Arriving>,
    #[wire(description = "The libraries `arriving` is about, by name. Left out when the reader has only one library.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub arriving_from: Option<Vec<String>>,
    #[wire(description = "Whether the libraries `arriving` is about haven't answered for a minute or longer.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub silent_for_a_while: Option<bool>,
    #[wire(
        description = "Where each letter begins, in the list's order. Only on the first page and only when letters is asked for. Left out while the library's list isn't ready."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub letters: Option<Vec<LetterAt>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct LetterAt {
    #[wire(description = "A to Z, or # for digits, signs and other alphabets.")]
    pub letter: String,
    #[wire(
        description = "The place of the letter's first book in this list, counted from 0.",
        minimum = 0
    )]
    pub at: i64,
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
    #[wire(
        description = "Words in the book, as the library counts them. Counted in the book's own text once the reader has opened it."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 1)]
    pub words: Option<i64>,
    #[wire(description = "Words after the reader's place, counted in the book's own text. Only for an opened book.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0)]
    pub words_left: Option<i64>,
    #[wire(description = "The signed-in reader's own rating.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub rating: Option<ShelfBookRating>,
    #[wire(
        description = "When the reader last finished the book, in seconds since 1970. Only for a finished book whose day is known."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, format = "int64")]
    pub finished_at: Option<i64>,
    #[wire(description = "Everyone who wrote the book, in the library's order. Each ID opens that author.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub authors: Option<Vec<BookAuthor>>,
    #[wire(description = "The year the work first came out, negative for BC; year is the edition's.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub first_published: Option<i64>,
    #[wire(description = "The recording of the book, when the library has one.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub recording: Option<BookRecording>,
    #[wire(
        description = "Left out while the library's cover is fine or unchecked. none: there is no cover file. replaced: the file is a printed page, a blank sheet or a picture shared by unrelated books, so a cover is drawn instead. original: it would be replaced, but this reader chose the file."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub cover_state: Option<CoverState>,
    #[wire(
        description = "The library the reader started the book in, when their place in the text isn't known yet. Say so instead of showing progressPercent, which is only a share of that library's pages."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub started_in: Option<String>,
    #[wire(description = "True when the place comes from the reader's library and is only as close as it can tell.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub estimate: Option<bool>,
    #[wire(
        description = "What the book is about, as plain text. Only when one book is asked for, never in a list, and left out when nothing is known."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub summary: Option<String>,
    #[wire(
        description = "At most four genres in the library's order, without codes, names or places. Only when one book is asked for, never in a list, and left out when none is known."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub genres: Option<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ShelfBookRating {
    #[serde(rename = "loved")]
    Loved,
    #[serde(rename = "liked")]
    Liked,
    #[serde(rename = "not")]
    Not,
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

pub(super) fn register_questions_and_words(registry: &mut crate::wire::Registry) {
    catch_up::register(registry);
    registry.include::<ShelfCounts>();
    test_me::register(registry);
    chapter_question::register(registry);
    words::register(registry);
    xray::register(registry);
}
