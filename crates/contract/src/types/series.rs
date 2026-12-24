use serde::{Deserialize, Serialize};

use super::{CoverBook, ProviderId, ShelfBook};
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SeriesDetail {
    pub id: ProviderId,
    pub name: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub author: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub author_id: Option<ProviderId>,
    pub books: Vec<ShelfBook>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub summary: Option<String>,
    #[wire(
        optional,
        description = "Whose text summary is: the series' own, or that of the book summaryBook names. Left out without a summary."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary_of: Option<SeriesSummaryOf>,
    #[wire(
        optional,
        description = "The ID of the book the summary belongs to: the first in the series that has one. Only when summaryOf is book."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary_book: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub genres: Option<Vec<String>>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub first_year: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub last_year: Option<i64>,
    #[wire(description = "The book to open next.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub next: Option<String>,
    #[wire(optional, description = "The description of the book in next, when it has one.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_summary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0)]
    pub read: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        schema = r#"{"type": "array", "items": {"type": "integer", "minimum": 1}, "description": "The whole volume numbers the reader's libraries lack, from the series' own numbering and its library's expected count (#136). Empty when none, or when the reader hides missing volumes."}"#
    )]
    pub missing: Option<Vec<i64>>,
    #[wire(
        description = "When the first of its books came out, only if that is known of every book the reader can open."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub published_from: Option<i64>,
    #[wire(
        description = "When the last of its books came out, only if that is known of every book the reader can open."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub published_to: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum SeriesSummaryOf {
    #[serde(rename = "series")]
    Series,
    #[serde(rename = "book")]
    Book,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SeriesGroup {
    pub id: ProviderId,
    pub name: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub books: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub author: Option<String>,
    #[wire(description = "The ID of the book whose cover stands for the series.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub cover: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub first_year: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub last_year: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0)]
    pub read: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub status: Option<SeriesGroupStatus>,
    #[wire(description = "The letter to file under, A to Z without accents, or # for the rest.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, min_length = 1, max_length = 1)]
    pub letter: Option<String>,
    #[wire(
        description = "When the first of its books came out, only if that is known of every book the reader can open."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub published_from: Option<i64>,
    #[wire(
        description = "When the last of its books came out, only if that is known of every book the reader can open."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub published_to: Option<i64>,
    #[wire(
        description = "Up to three books, when asked for with covers: the one being read, then the next, then the rest in order."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub covers: Option<Vec<CoverBook>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        schema = r#"{"type": "array", "items": {"type": "integer", "minimum": 1}, "description": "The whole volume numbers the reader's libraries lack, when asked for with covers. Left out when none, or when the reader hides them."}"#
    )]
    pub missing: Option<Vec<i64>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum SeriesGroupStatus {
    #[serde(rename = "unread")]
    Unread,
    #[serde(rename = "reading")]
    Reading,
    #[serde(rename = "finished")]
    Finished,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SeriesGroups {
    pub series: Vec<SeriesGroup>,
}
