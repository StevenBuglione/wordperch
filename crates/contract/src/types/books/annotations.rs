use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::wire::Wire;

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
    #[wire(
        description = "The name of the place's chapter in the book's own table of contents: the last entry at or before it."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 200)]
    pub chapter_title: Option<String>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        max_length = 200,
        description = "The name of the passage's chapter in the book's own table of contents: the last entry at or before it. Absent when there is none."
    )]
    pub chapter_title: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub placement: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub revision: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        max_length = 60,
        description = "The name the reader gave the AI agent that added this note. Absent when the reader wrote it."
    )]
    pub author: Option<String>,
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
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SavedParagraph {
    pub note_id: String,
}
