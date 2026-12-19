use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TurnRequest {
    pub query: String,
    #[serde(default)]
    pub edition_id: Option<String>,
    #[serde(default)]
    pub href: String,
    #[serde(default)]
    pub offset: i32,
    #[serde(default)]
    pub screen_revision: i32,
    #[serde(default)]
    pub target_display_id: Option<String>,
    #[serde(default)]
    pub pending_turn_id: Option<String>,
    #[serde(default)]
    pub temporary_chapter_href: Option<String>,
    #[serde(default = "jeff")]
    pub assistant_name: String,
    #[serde(default)]
    pub operation_id: Option<String>,
    #[serde(default)]
    pub available_candidates: Vec<CandidateOption>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CandidateOption {
    pub option_id: String,
    pub ordinal: i32,
    pub label: String,
    #[serde(default)]
    pub series_id: Option<String>,
    #[serde(default)]
    pub edition_id: Option<String>,
    #[serde(default)]
    pub href: Option<String>,
    #[serde(default)]
    pub requested_wpm: Option<i32>,
}

pub fn jeff() -> String {
    "Jeff".to_owned()
}
