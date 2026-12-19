use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(
    description = "An answer drawn only from what the reader has read, here or in Kavita's reader, up to Chapter upTo"
)]
pub struct AskAnswer {
    pub question: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub book_title: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub up_to: Option<i64>,
    pub title: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub subtitle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub facts: Option<Vec<String>>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub because: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub moments_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub moments: Option<Vec<AskMoment>>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub note: Option<AskNote>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub chapters: Option<Vec<i64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub used_note: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub follow_ups: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub components: Option<Vec<String>>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub open_ui: Option<String>,
    #[wire(description = "True when the server's reading model wrote it; false when it is the book's passages alone")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub written: Option<bool>,
    #[wire(description = "Why nothing could be answered, in plain words")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub empty: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub parts: Option<Vec<AskPart>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AskMoment {
    pub chapter: i64,
    pub label: String,
    pub quote: String,
    pub href: String,
    pub start: i64,
    pub end: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AskNote {
    #[serde(default)]
    #[wire(optional, nullable)]
    pub chapter: Option<i64>,
    pub body: String,
    pub quote: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AskPart {
    pub id: String,
    #[wire(description = "table, glossary, chart, chapters, notes or quiz; an unknown kind shows as text")]
    pub kind: String,
    pub title: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub caption: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub columns: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub rows: Option<Vec<Vec<String>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub tabs: Option<Vec<AskTab>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub bars: Option<Vec<AskPartBarsItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub notes: Option<Vec<AskNote>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub quiz: Option<Vec<AskPartQuizItem>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(inline)]
pub struct AskPartBarsItem {
    pub label: String,
    pub value: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(inline)]
pub struct AskPartQuizItem {
    pub question: String,
    pub choices: Vec<String>,
    pub answer: i64,
    pub explain: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AskRequest {
    #[serde(default)]
    #[wire(optional, nullable)]
    pub choice: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable, format = "uuid")]
    pub operation_id: Option<String>,
    #[wire(min_length = 2, max_length = 300)]
    pub question: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub note_id: Option<String>,
    #[wire(description = "The question before this one, for a follow-up")]
    #[serde(default)]
    #[wire(optional, nullable, max_length = 300)]
    pub previous: Option<String>,
    #[wire(
        description = "The model picked in the chat for this answer (#241), on an account that lets the reader pick one."
    )]
    #[serde(default)]
    #[wire(optional, nullable, max_length = 200)]
    pub model: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AskTab {
    pub name: String,
    pub entries: Vec<AskTabEntriesItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(inline)]
pub struct AskTabEntriesItem {
    pub term: String,
    pub detail: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub chapter: Option<i64>,
}
