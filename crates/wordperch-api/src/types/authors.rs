//! Wire types first used by the `authors` routes.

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
    /// The ID of one of their books, for a cover.
    #[serde(default)]
    #[wire(optional, nullable)]
    pub cover: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub read: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub status: Option<String>,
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
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Authors {
    pub authors: Vec<Author>,
}
