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
    description = "The agent changed a notebook page, or undid such a change. The app reads the page again if it is open and answers with `painted` once it is drawn. The agent says it is done only then."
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(description = "Which way the reader has to scroll to see a change.")]
#[serde(rename_all = "snake_case")]
pub enum VoiceOutOfSight {
    Above,
    Below,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "The `wrote` with this number, and every one before it, is on the page.")]
pub struct VoicePainted {
    #[wire(constant = "painted")]
    pub r#type: String,
    pub number: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Where this one is when the reader can't see it, because they were typing or scrolling and the page stayed where it was. Absent when it is on screen. The agent then says where it is and not that it is showing."
    )]
    pub out_of_sight: Option<VoiceOutOfSight>,
}
