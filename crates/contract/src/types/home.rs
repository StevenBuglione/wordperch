use serde::{Deserialize, Serialize};

use super::{Arriving, BookAuthor, BookRecording, BorrowedLoan, CardReview, CatchUpPlace, CoverState, ShelfBookRating};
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
    #[wire(description = "Flashcards due for review.")]
    #[serde(rename = "cards")]
    Cards,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct Home {
    #[wire(
        description = "Home's curated rows, each with at least three books; at most five. The household edition's themed rows are among them."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub shelves: Option<Vec<HomeShelf>>,
    #[wire(description = "The paired display's name; absent for a signed-in reader.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub device_name: Option<String>,
    pub reader_name: String,
    pub can_read: bool,
    #[wire(
        description = "The reader's Kavita account can see no library on this server, as against a library with no books yet."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub no_library: Option<bool>,
    #[wire(
        description = "The server can't reach the library: only books the reader may still read offline are listed (#93)."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub library_offline: Option<bool>,
    #[wire(
        description = "Set while a library of the reader's hasn't sent all its books yet or isn't answering, so an empty Home isn't an empty library."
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
        description = "The libraries that refused this reader's key, by name, while others still answer. Their books are missing until the reader links them again."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub link_again: Option<Vec<String>>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub featured: Option<HomeBook>,
    pub books: Vec<HomeBook>,
    pub notes: Vec<HomeNote>,
    #[serde(default)]
    #[wire(
        optional,
        schema = r#"{"type": ["object", "null"], "description": "Always null: presenting on a display was retired in M10. Kept for older TV builds."}"#
    )]
    pub presentation: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub helpers: Option<super::HomeHelpers>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub reading: Option<Vec<HomeBook>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub catch_up: Option<Vec<CatchUp>>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub passage: Option<Passage>,
    #[wire(description = "Books the reader queued to read next, newest first.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub up_next: Option<Vec<HomeBook>>,
    #[wire(description = "One of the reader's own highlights from more than 60 days ago, the same all day.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub highlight: Option<HomeHighlight>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct HomeBook {
    #[wire(format = "uuid")]
    pub id: String,
    pub title: String,
    pub library: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub author: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub edition_id: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub section_href: Option<String>,
    #[wire(minimum = 0, maximum = 100)]
    pub progress_percent: i64,
    pub cover_path: String,
    #[wire(description = "Chapter the reader is in, counting chapter-length sections.")]
    #[serde(default)]
    #[wire(optional, nullable, minimum = 1)]
    pub chapter: Option<i64>,
    #[wire(description = "The name of the chapter the reader is in, from the book's own table of contents.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 200)]
    pub chapter_title: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable, minimum = 0)]
    pub chapters: Option<i64>,
    #[wire(description = "At 250 words a minute; clients use wordsLeft at the reader's Reading speed.")]
    #[serde(default)]
    #[wire(optional, nullable, minimum = 0)]
    pub minutes_left: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, minimum = 0)]
    pub minutes: Option<i64>,
    #[wire(description = "Words left from the reader's place to the end of the book.")]
    #[serde(default)]
    #[wire(optional, nullable, minimum = 0)]
    pub words_left: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, minimum = 0)]
    pub words: Option<i64>,
    #[wire(description = "Another reader lent the book to this one (#100)")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub loan: Option<BorrowedLoan>,
    #[wire(
        description = "A line about where the book falls, such as \"Book 4 isn't in your library\" under Next in your series (#136)."
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub note: Option<String>,
    #[wire(description = "Words left from the reader's place to the end of the chapter they are in.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0)]
    pub chapter_words_left: Option<i64>,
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
    #[wire(
        description = "The last reading or listening on any device, in seconds since 1970. Only for a book the reader is in the middle of."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, format = "int64")]
    pub last_read_at: Option<i64>,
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
    #[wire(description = "Only on the featured book, for a reader who may be coming back to it (#385).")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub returning: Option<HomeReturning>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct HomeReturning {
    #[wire(description = "The last reading on any device, in seconds since 1970. Never later than now.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, format = "int64")]
    pub last_read_at: Option<i64>,
    #[wire(minimum = 0)]
    pub minutes_read: i64,
    #[wire(description = "The reader has finished the book before.")]
    pub again: bool,
    #[wire(description = "Where they stopped.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub stopped: Option<CatchUpPlace>,
    #[wire(description = "Only when one was already written for this place. Home never asks an AI.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub sentence: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct HomeHighlight {
    pub id: String,
    pub quote: String,
    pub book_id: String,
    pub book_title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 1)]
    pub chapter: Option<i64>,
    #[wire(
        description = "The name of the place's chapter in the book's own table of contents: the last entry at or before it."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 200)]
    pub chapter_title: Option<String>,
    #[wire(description = "Where in the book: a section's href, then # and the offset of the passage")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub href: Option<String>,
    #[wire(format = "int64")]
    pub created_at: i64,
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
    #[wire(description = "highlight or note for the reader's own, study for a saved study note")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub kind: Option<HomeNoteKind>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub quote: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book_id: Option<String>,
    #[wire(description = "Where in the book: a section's href, then # and the offset of the passage")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub href: Option<String>,
    #[wire(description = "The note's revision, for a reader's own note.")]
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
    #[wire(
        description = "Every themed row of the household edition is season; theme tells them apart. borrowed holds the books other readers lent this one (#100)."
    )]
    pub id: HomeShelfId,
    pub title: String,
    #[wire(description = "The row's \"Why this row\" line.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub why: Option<String>,
    #[wire(description = "A themed row's theme or owner date, such as halloween.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub theme: Option<String>,
    #[wire(description = "A design token's theme accent.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub accent: Option<HomeShelfAccent>,
    #[wire(description = "The row shows right after Continue reading.")]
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
    #[serde(default)]
    #[wire(optional, nullable)]
    pub chapter: Option<i64>,
}

pub(super) fn register(registry: &mut crate::wire::Registry) {
    registry.include::<CatchUp>();
    registry.include::<Home>();
    registry.include::<HomeBook>();
    registry.include::<HomeHighlight>();
    registry.include::<HomeNote>();
    registry.include::<HomeReturning>();
    registry.include::<HomeShelf>();
    registry.include::<Passage>();
}
