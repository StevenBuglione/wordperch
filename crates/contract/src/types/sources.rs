use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct OutsideSources {
    #[wire(description = "The sources that say something about a book's writer, the first one first.")]
    pub people: Vec<OutsideSource>,
    #[wire(description = "The sources that say something about a book, the first one first.")]
    pub books: Vec<OutsideSource>,
    pub authors: OutsideProgress,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct OutsideSource {
    #[wire(description = "The id of the plugin that asks the source.")]
    pub id: String,
    pub name: String,
    #[wire(
        description = "Whether an admin has turned its lookups on. Until then it is asked nothing, even if its plugin is on."
    )]
    pub on: bool,
    #[wire(description = "What it can say, such as biography, portrait or years.")]
    pub supplies: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The hosts it sends requests to, and no others. What an admin agrees to by turning it on."
    )]
    pub hosts: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct OutsideProgress {
    #[wire(
        minimum = 0,
        description = "How many authors may be looked up. One whose books are all private isn't."
    )]
    pub total: i64,
    #[wire(minimum = 0, description = "How many of them are still to be looked up.")]
    pub waiting: i64,
    #[wire(minimum = 0, description = "How many of them a source knows.")]
    pub found: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OutsideSourceSwitch {
    pub on: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OutsideSourceOrder {
    #[wire(
        max_items = 100,
        description = "The ids of the sources, the first one first. A source that isn't named comes after those that are."
    )]
    pub order: Vec<String>,
}
