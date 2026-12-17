//! Wire types first used by the `devices` routes.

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
#[serde(transparent)]
#[wire(schema = r##"{"type": "array", "items": {"$ref": "#/components/schemas/DisplayDevice"}}"##)]
pub struct DisplayDevices(pub serde_json::Value);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct RemoteCommandInput {
    /// pause, play, next or previous for a TV that is reading; open:<book id> asks a TV that is on to open that
    /// book at the reader's place (409 display_not_on when it is off).
    pub action: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct RemoteNow {
    pub device_id: String,
    pub device: String,
    pub live: bool,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub mode: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book_id: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub title: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub chapter: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub href: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub offset: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub playing: Option<bool>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub passage: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub passage_start: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub passage_end: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub updated_at: Option<i64>,
}
