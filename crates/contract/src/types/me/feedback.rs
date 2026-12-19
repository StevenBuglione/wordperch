use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct FeedbackInput {
    pub kind: FeedbackInputKind,
    #[wire(min_length = 1, max_length = 4000)]
    pub body: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book_id: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable, max_length = 8000)]
    pub diagnostics: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum FeedbackInputKind {
    #[serde(rename = "idea")]
    Idea,
    #[serde(rename = "problem")]
    Problem,
    #[serde(rename = "book")]
    Book,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct FeedbackItem {
    pub id: String,
    pub reader: String,
    pub kind: FeedbackItemKind,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book_id: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book_title: Option<String>,
    pub body: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub diagnostics: Option<String>,
    pub state: FeedbackItemState,
    pub created_at: i64,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub reply: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub reply_up_to: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum FeedbackItemKind {
    #[serde(rename = "idea")]
    Idea,
    #[serde(rename = "problem")]
    Problem,
    #[serde(rename = "book")]
    Book,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum FeedbackItemState {
    #[serde(rename = "new")]
    New,
    #[serde(rename = "read")]
    Read,
    #[serde(rename = "done")]
    Done,
}
