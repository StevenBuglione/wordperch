use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AdminHome {
    pub ai: bool,
    #[wire(description = "Whether the server has a pinned local model.")]
    pub ai_available: bool,
    #[serde(default)]
    #[wire(optional, nullable, format = "date")]
    pub frozen: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub pinned: Option<String>,
    pub themes: Vec<AdminHomeTheme>,
    pub dates: Vec<AdminHomeDate>,
    pub today: AdminHomeEdition,
    pub tomorrow: AdminHomeEdition,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AdminHomeChange {
    #[serde(default)]
    #[wire(optional, nullable)]
    pub ai: Option<bool>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub frozen: Option<bool>,
    #[wire(description = "A theme or date to pin, or an empty string to unpin.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub pin: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub turn_off: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub turn_on: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AdminHomeDate {
    pub id: String,
    pub title: String,
    #[wire(format = "date")]
    pub starts: String,
    #[wire(format = "date")]
    pub ends: String,
    pub words: Vec<String>,
    pub off: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AdminHomeDateInput {
    #[wire(min_length = 2, max_length = 40)]
    pub title: String,
    #[wire(format = "date")]
    pub starts: String,
    #[wire(format = "date")]
    pub ends: String,
    #[wire(
        schema = r#"{"type": "array", "minItems": 1, "maxItems": 8, "items": {"type": "string", "maxLength": 40}}"#
    )]
    pub words: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AdminHomeEdition {
    #[wire(format = "date")]
    pub day: String,
    pub source: AdminHomeEditionSource,
    pub rows: Vec<AdminHomeRow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AdminHomeEditionSource {
    #[serde(rename = "rules")]
    Rules,
    #[serde(rename = "model")]
    Model,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AdminHomeRow {
    pub theme: String,
    pub title: String,
    pub why: String,
    pub accent: String,
    #[wire(description = "How many books the row offers the household.")]
    pub books: i64,
    #[wire(description = "The first few books' titles.")]
    pub sample: Vec<String>,
    pub lead: bool,
    pub pinned: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AdminHomeTheme {
    pub id: String,
    pub title: String,
    #[wire(description = "Its current or next window, such as Oct 1 – Oct 31.")]
    pub window: String,
    pub showing: bool,
    pub off: bool,
}
