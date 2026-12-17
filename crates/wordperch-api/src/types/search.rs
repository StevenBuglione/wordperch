//! Wire types first used by the `search` routes.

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
pub struct PersonResult {
    pub name: String,
    pub kind: PersonResultKind,
    pub book_id: String,
    pub book_title: String,
    /// Mentions up to where the reader is in that book.
    pub mentions: i64,
    pub first_chapter: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum PersonResultKind {
    #[serde(rename = "person")]
    Person,
    #[serde(rename = "place")]
    Place,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SearchResults {
    pub query: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub top: Option<ShelfBook>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub books: Option<Vec<ShelfBook>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub series: Option<Vec<SeriesGroup>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub authors: Option<Vec<Author>>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub suggestion: Option<String>,
    /// People and places met so far in the reader's books, never past their place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub people: Option<Vec<PersonResult>>,
}
