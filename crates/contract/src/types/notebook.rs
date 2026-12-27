use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CardGrade {
    #[wire(pattern = "^[a-f0-9]{32}$")]
    pub review_id: String,
    #[wire(minimum = 0)]
    pub revision: i64,
    pub recalled: bool,
    #[wire(format = "uuid")]
    pub operation_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CardReview {
    #[wire(pattern = "^[a-f0-9]{32}$")]
    pub id: String,
    #[wire(minimum = 0)]
    pub revision: i64,
    #[wire(minimum = 0, maximum = 5)]
    pub streak: i64,
    #[wire(minimum = 0)]
    pub due_at: i64,
    pub due: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayCinemaNote {
    pub id: String,
    pub title: String,
    pub book_title: String,
    pub chapter: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        max_length = 200,
        description = "The name of the passage's chapter in the book's own table of contents: the last entry at or before it. Absent when there is none."
    )]
    pub chapter_title: Option<String>,
    pub body: String,
    pub created_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub kind: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub quote: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book_id: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub href: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub review: Option<CardReview>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub revision: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        schema = r#"{"type": ["string", "null"], "enum": ["review", "left", null], "description": "A reader's note whose passage isn't in the edition they read: review while it is anchored to another edition (#188), left once they kept it without a place."}"#
    )]
    pub placement: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        max_length = 60,
        description = "The name the reader gave the AI agent that added this note. Absent when the reader wrote it."
    )]
    pub author: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NotebookPage {
    pub notes: Vec<DisplayCinemaNote>,
    pub more: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub forms: Option<BTreeMap<String, Vec<String>>>,
}

pub(super) fn register(registry: &mut crate::wire::Registry) {
    registry.include::<CardGrade>();
    registry.include::<CardReview>();
    registry.include::<DisplayCinemaNote>();
    registry.include::<NotebookPage>();
}
