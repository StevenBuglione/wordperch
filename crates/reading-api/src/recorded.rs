use serde::{Deserialize, Serialize};

use crate::music::Kind;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Recording {
    #[serde(default)]
    pub book_id: String,
    pub title: String,
    pub audiobook_id: String,
    pub version: String,
    #[serde(default)]
    pub narrator: Option<String>,
    #[serde(default)]
    pub place: Option<Place>,
    #[serde(default)]
    pub music: Vec<Music>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    pub part: u32,
    pub at_ms: i64,
    pub saved_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Music {
    #[serde(default)]
    pub chapter: Option<u32>,
    pub kind: Kind,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub item: String,
    #[serde(default)]
    pub item_title: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Restored {
    pub places: i32,
    pub music: i32,
    pub already_here: i32,
    pub missing: Vec<String>,
}
