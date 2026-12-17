//! Wire types first used by the `home` routes.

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
pub struct CatchUp {
    pub kind: CatchUpKind,
    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum CatchUpKind {
    #[serde(rename = "recap")]
    Recap,
    #[serde(rename = "cast")]
    Cast,
    #[serde(rename = "quiz")]
    Quiz,
    #[serde(rename = "notes")]
    Notes,
    /// Flashcards due for review.
    #[serde(rename = "cards")]
    Cards,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct Home {
    /// Home's curated rows, each with at least three books; at most five. The household edition's themed rows
    /// are among them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub shelves: Option<Vec<HomeShelf>>,
    /// The paired display's name; absent for a signed-in reader.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub device_name: Option<String>,
    pub reader_name: String,
    pub can_read: bool,
    /// The reader's Kavita account can see no library on this server, as against a library with no books yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub no_library: Option<bool>,
    /// The server can't reach the library: only books the reader may still read offline are listed (#93).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub library_offline: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub featured: Option<HomeBook>,
    pub books: Vec<HomeBook>,
    pub notes: Vec<HomeNote>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        schema = r#"{"type": "object", "description": "A presentation sent to this display, for paired displays only."}"#
    )]
    pub presentation: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub reading: Option<Vec<HomeBook>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub catch_up: Option<Vec<CatchUp>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub passage: Option<Passage>,
    /// Books the reader queued to read next, newest first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub up_next: Option<Vec<HomeBook>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct HomeBook {
    #[wire(format = "uuid")]
    pub id: String,
    pub title: String,
    pub library: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub edition_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub section_href: Option<String>,
    #[wire(minimum = 0, maximum = 100)]
    pub progress_percent: i64,
    pub cover_path: String,
    /// Chapter the reader is in, counting chapter-length sections.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 1)]
    pub chapter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0)]
    pub chapters: Option<i64>,
    /// At 250 words a minute; clients use wordsLeft at the reader's Reading speed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0)]
    pub minutes_left: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0)]
    pub minutes: Option<i64>,
    /// Words left from the reader's place to the end of the book.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0)]
    pub words_left: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0)]
    pub words: Option<i64>,
    /// Another reader lent the book to this one (#100)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub loan: Option<BorrowedLoan>,
    /// A line about where the book falls, such as "Book 4 isn't in your library" under Next in your series
    /// (#136).
    #[serde(default)]
    #[wire(optional, nullable)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct HomeNote {
    pub id: String,
    pub title: String,
    pub book_title: String,
    pub chapter: String,
    pub body: String,
    pub created_at: i64,
    /// highlight or note for the reader's own, study for a saved study note
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub kind: Option<HomeNoteKind>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub quote: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book_id: Option<String>,
    /// Where in the book: a section's href, then # and the offset of the passage
    #[serde(default)]
    #[wire(optional, nullable)]
    pub href: Option<String>,
    /// The note's revision, for a reader's own note.
    #[serde(default)]
    #[wire(optional, nullable)]
    pub revision: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub review: Option<CardReview>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        schema = r#"{"type": ["string", "null"], "enum": ["review", "left", null], "description": "A reader's note whose passage isn't in the edition they read: review while it is anchored to another edition (#188), left once they kept it without a place."}"#
    )]
    pub placement: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum HomeNoteKind {
    #[serde(rename = "study")]
    Study,
    #[serde(rename = "highlight")]
    Highlight,
    #[serde(rename = "note")]
    Note,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct HomeShelf {
    /// Every themed row of the household edition is season; theme tells them apart. borrowed holds the books
    /// other readers lent this one (#100).
    pub id: HomeShelfId,
    pub title: String,
    /// The row's "Why this row" line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub why: Option<String>,
    /// A themed row's theme or owner date, such as halloween.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub theme: Option<String>,
    /// A design token's theme accent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub accent: Option<HomeShelfAccent>,
    /// The row shows right after Continue reading.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub lead: Option<bool>,
    pub books: Vec<HomeBook>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum HomeShelfAccent {
    #[serde(rename = "ember")]
    Ember,
    #[serde(rename = "amber")]
    Amber,
    #[serde(rename = "pine")]
    Pine,
    #[serde(rename = "frost")]
    Frost,
    #[serde(rename = "rose")]
    Rose,
    #[serde(rename = "bloom")]
    Bloom,
    #[serde(rename = "tide")]
    Tide,
    #[serde(rename = "ink")]
    Ink,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum HomeShelfId {
    #[serde(rename = "borrowed")]
    Borrowed,
    #[serde(rename = "series")]
    Series,
    #[serde(rename = "authors")]
    Authors,
    #[serde(rename = "short")]
    Short,
    #[serde(rename = "shelf")]
    Shelf,
    #[serde(rename = "because")]
    Because,
    #[serde(rename = "season")]
    Season,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct Passage {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub chapter: Option<i64>,
}
