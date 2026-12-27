use std::collections::BTreeMap;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

use super::{NoteBlockInput, NoteSource, NoteSpan};
use crate::wire::{Registry, Value, Wire, tagged};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(description = "Operations are applied in order, all or none.")]
pub struct NotePageEdit {
    #[wire(
        pattern = "^[A-Za-z0-9_-]{8,64}$",
        description = "Sending the same one again changes nothing and answers as before."
    )]
    pub operation_id: String,
    #[wire(
        minimum = 1,
        description = "The revision of the page these operations were made from."
    )]
    pub revision: i64,
    #[wire(description = "From 1 to 200.")]
    pub operations: Vec<NoteOperation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(description = "Adds a block after or before another one, or at the end when neither is given.")]
pub struct NoteInsertBlock {
    #[wire(pattern = "^insert$")]
    pub r#type: String,
    pub block: NoteBlockInput,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 64)]
    pub after: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 64)]
    pub before: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(
    description = "Changes only what is sent. New text without spans clears them, because they count from its start."
)]
pub struct NoteChangeBlock {
    #[wire(pattern = "^change$")]
    pub r#type: String,
    #[wire(max_length = 64)]
    pub block: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, pattern = "^[a-z][a-z0-9_]{0,31}$")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 20000)]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0, maximum = 8)]
    pub depth: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "All of them; an empty object clears them.")]
    pub fields: Option<BTreeMap<String, Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub spans: Option<Vec<NoteSpan>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub sources: Option<Vec<NoteSource>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(description = "Moves a block after or before another one, or to the end when neither is given.")]
pub struct NoteMoveBlock {
    #[wire(pattern = "^move$")]
    pub r#type: String,
    #[wire(max_length = 64)]
    pub block: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 64)]
    pub after: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 64)]
    pub before: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NoteRemoveBlock {
    #[wire(pattern = "^remove$")]
    pub r#type: String,
    #[wire(max_length = 64)]
    pub block: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NoteSetTitle {
    #[wire(pattern = "^title$")]
    pub r#type: String,
    #[wire(max_length = 200)]
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NoteSetLayout {
    #[wire(pattern = "^layout$")]
    pub r#type: String,
    #[wire(pattern = "^[a-z][a-z0-9-]{0,31}$")]
    pub layout: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NoteSetKind {
    #[wire(pattern = "^kind$")]
    pub r#type: String,
    #[wire(
        description = "What the page is about.",
        pattern = "^(page|idea|person|question|story)$"
    )]
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum NoteOperation {
    Insert(NoteInsertBlock),
    Change(NoteChangeBlock),
    Move(NoteMoveBlock),
    Remove(NoteRemoveBlock),
    Title(NoteSetTitle),
    Layout(NoteSetLayout),
    Kind(NoteSetKind),
}

impl Wire for NoteOperation {
    fn reference(registry: &mut Registry) -> Value {
        registry.named("NoteOperation", |registry| {
            tagged(
                registry,
                "One small edit of a page, told apart by type.",
                "type",
                &[
                    ("insert", NoteInsertBlock::reference),
                    ("change", NoteChangeBlock::reference),
                    ("move", NoteMoveBlock::reference),
                    ("remove", NoteRemoveBlock::reference),
                    ("title", NoteSetTitle::reference),
                    ("layout", NoteSetLayout::reference),
                    ("kind", NoteSetKind::reference),
                ],
            )
        })
    }
}

impl<'de> Deserialize<'de> for NoteOperation {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        match value.get("type").and_then(Value::as_str) {
            Some("insert") => serde_json::from_value(value).map(Self::Insert),
            Some("change") => serde_json::from_value(value).map(Self::Change),
            Some("move") => serde_json::from_value(value).map(Self::Move),
            Some("remove") => serde_json::from_value(value).map(Self::Remove),
            Some("title") => serde_json::from_value(value).map(Self::Title),
            Some("layout") => serde_json::from_value(value).map(Self::Layout),
            Some("kind") => serde_json::from_value(value).map(Self::Kind),
            other => return Err(D::Error::custom(format!("unknown operation {other:?}"))),
        }
        .map_err(D::Error::custom)
    }
}
