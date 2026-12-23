use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[wire(
    description = "The notebook page the reader has open now and the block they have chosen on it. Without a page, they have left it. Sent when either changes, by an app that said `pages`."
)]
pub struct VoicePage {
    #[wire(constant = "page")]
    pub r#type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable, max_length = 64)]
    pub page: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable, max_length = 64)]
    pub block: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[wire(
    description = "The agent changed a notebook page, or undid such a change. The app reads the page again if it is open and answers with `painted` once it is on screen. The agent says it is done only then."
)]
pub struct VoiceWrote {
    #[wire(constant = "wrote")]
    pub r#type: String,
    #[wire(description = "Counts up from 1 in one session.")]
    pub number: i64,
    pub page: String,
    pub change: String,
    #[wire(description = "The page's revision with it.")]
    pub revision: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[wire(description = "The `wrote` with this number, and every one before it, is on screen.")]
pub struct VoicePainted {
    #[wire(constant = "painted")]
    pub r#type: String,
    pub number: i64,
}
