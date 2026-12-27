use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "Half-open UTF-16 offsets in the original resource, verified inside confirmed reading progress.")]
pub struct WordLocation {
    pub edition: String,
    pub href: String,
    #[wire(minimum = 0)]
    pub start: i64,
    #[wire(minimum = 1)]
    pub end: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct WordLookup {
    pub word: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub part_of_speech: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub definition: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub defined_by: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub define_reason: Option<String>,
    #[wire(description = "What `defineReason` says, for an app that words it in the reader's language.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub define_code: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub translate_to: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub translation: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub sentence_translation: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub translate_reason: Option<String>,
    #[wire(description = "What `translateReason` says, for an app that words it in the reader's language.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub translate_code: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub up_to: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub count: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub first_chapter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub moments: Option<Vec<WordMoment>>,
    #[wire(
        description = "Defining or translating needs an AI account the reader hasn't connected or chosen for Word (#207); the sheet links to connecting one."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub needs_account: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct WordMoment {
    pub chapter: i64,
    pub quote: String,
    pub href: String,
    pub start: i64,
    pub end: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct WordRequest {
    #[wire(description = "New readers supply a location and operationId and omit sentence.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub location: Option<WordLocation>,
    #[serde(default)]
    #[wire(optional, nullable, format = "uuid")]
    pub operation_id: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub choice: Option<String>,
    pub word: String,
    #[wire(description = "Legacy sentence hint. A model receives only text matched to the reader’s confirmed source.")]
    #[serde(default)]
    #[wire(optional, nullable, deprecated)]
    pub sentence: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub translate_to: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub define: Option<bool>,
    #[wire(
        description = "The model picked in the chat for this lookup (#241), on an account that lets the reader pick one."
    )]
    #[serde(default)]
    #[wire(optional, nullable, max_length = 200)]
    pub model: Option<String>,
}

pub(super) fn register(registry: &mut crate::wire::Registry) {
    registry.include::<WordLocation>();
    registry.include::<WordLookup>();
    registry.include::<WordMoment>();
    registry.include::<WordRequest>();
}
