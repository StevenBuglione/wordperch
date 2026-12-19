use crate::Hosts;
use crate::config::Config;
use serde::{Deserialize, Serialize};
use wordperch_core::db::Db;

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TurnResponse {
    pub turn_id: String,
    pub assistant_name: String,
    pub intent: String,
    pub reply: String,
    #[serde(default)]
    pub citations: Vec<Citation>,
    #[serde(default)]
    pub receipt: Option<Receipt>,
    #[serde(default)]
    pub pending_options: Vec<CandidateOption>,
    #[serde(default)]
    pub pending_expires_at: Option<i64>,
    #[serde(default)]
    pub used_temporary_chapter: Option<String>,
}

impl TurnResponse {
    pub fn new(turn_id: &str, assistant_name: &str, intent: &str, reply: &str) -> Self {
        TurnResponse {
            turn_id: turn_id.to_owned(),
            assistant_name: assistant_name.to_owned(),
            intent: intent.to_owned(),
            reply: reply.to_owned(),
            citations: Vec::new(),
            receipt: None,
            pending_options: Vec::new(),
            pending_expires_at: None,
            used_temporary_chapter: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Citation {
    pub edition_id: String,
    pub href: String,
    pub start: i32,
    pub end: i32,
    pub quote: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Receipt {
    pub action: String,
    #[serde(default)]
    pub applied_wpm: Option<i32>,
    #[serde(default)]
    pub chosen_series_id: Option<String>,
    #[serde(default)]
    pub chosen_edition_id: Option<String>,
    #[serde(default)]
    pub chosen_href: Option<String>,
    #[serde(default)]
    pub presentation_revision: Option<i32>,
    #[serde(default)]
    pub cancelled: bool,
}

pub trait TurnsCalls<D: Db, I: Hosts<D>> {
    fn run_turn<C: Config<D>>(
        db: &D::Conn,
        principal: &str,
        request: &TurnRequest,
        now: i64,
    ) -> Result<TurnResponse, D::Failure>;
}
