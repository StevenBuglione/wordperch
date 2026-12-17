//! Wire types first used by the `series` routes.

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub genres: Option<Vec<String>>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub first_year: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub last_year: Option<i64>,
    /// The book to open next.
    #[serde(default)]
    #[wire(optional, nullable)]
    pub next: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0)]
    pub read: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        schema = r#"{"type": "array", "items": {"type": "integer", "minimum": 1}, "description": "The whole volume numbers the reader's libraries lack, from the series' own numbering and its library's expected count (#136). Empty when none, or when the reader hides missing volumes."}"#
    )]
    pub missing: Option<Vec<i64>>,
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
    /// The ID of the book whose cover stands for the series.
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
