use serde::{Deserialize, Serialize};

use super::{CoverBook, ProviderId, ShelfBook};
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Author {
    pub id: ProviderId,
    pub name: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub books: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub series: Option<i64>,
    #[wire(description = "The ID of one of their books, for a cover.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub cover: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub read: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub status: Option<String>,
    #[wire(description = "The letter to file under, A to Z without accents, or # for the rest.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, min_length = 1, max_length = 1)]
    pub letter: Option<String>,
    #[wire(description = "Surname first, only when a library or source gave it.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub sort_name: Option<String>,
    #[wire(
        description = "Up to three books, when asked for with covers: the one being read, then the next, then the rest in order."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub covers: Option<Vec<CoverBook>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AuthorDetail {
    pub id: ProviderId,
    pub name: String,
    pub books: Vec<ShelfBook>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0)]
    pub read: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0)]
    pub reading: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0)]
    pub series: Option<i64>,
    #[wire(description = "Surname first, only when a library or source gave it.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub sort_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Authors {
    pub authors: Vec<Author>,
}
