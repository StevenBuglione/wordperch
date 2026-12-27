use serde::{Deserialize, Serialize};

use super::{BookAbout, BookEnrichment, BookOwnCover, BookSeries, ContentsEntry, PrintedStart, SectionInfo};
use crate::types::{HomeBook, HomeNote};
use crate::wire::Wire;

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
    #[wire(
        description = "The copies this reader can read, the one Read opens first. Left out when there is no choice."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub copies: Option<Vec<BookCopy>>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[wire(
        optional,
        description = "No library here has the book any more. Only someone who read it still finds it, with their notes."
    )]
    pub unavailable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
pub struct BookCopy {
    #[wire(description = "Send it as copy when preparing the book, to read this one.")]
    pub id: String,
    #[wire(description = "The library's name.")]
    pub library: String,
    #[wire(description = "epub, pdf or comic, when the library says so.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub format: Option<String>,
    #[wire(description = "The size of the file, known once the server has fetched it.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0, format = "int64")]
    pub bytes: Option<i64>,
}
