use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::types::{ModelOption, PluginPayer, UsageSummary};
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiModel {
    pub id: String,
    pub label: String,
    #[wire(description = "Why it can't be picked now.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub hint: Option<String>,
    #[wire(description = "One line on what it's good for, from its provider.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub description: Option<String>,
    #[wire(description = "How many tokens it reads at once.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub context: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub reasoning: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub tools: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub vision: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub free: Option<bool>,
    #[wire(description = "Per million tokens in and out, for a model the reader pays for.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub price: Option<String>,
    #[wire(description = "How an account groups its models: free or paid on OpenRouter.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub section: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiModelAccount {
    pub id: String,
    pub provider: String,
    pub label: String,
    pub monogram: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub account: Option<String>,
    pub cost_line: String,
    pub privacy_line: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub free: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        default = "false",
        description = "The reader pays for each use of this account's models, except the free ones."
    )]
    pub by_use: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub models: Option<Vec<AiModel>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "An account, by its choice id, and one of its models.")]
pub struct AiModelChoice {
    pub account: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub model: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiModelFavorites {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_items = 24)]
    pub favorites: Option<Vec<AiModelChoice>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiModels {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub accounts: Option<Vec<AiModelAccount>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub defaults: Option<BTreeMap<String, AiModelChoice>>,
    #[wire(description = "Models the reader starred (#241), listed first.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub favorites: Option<Vec<AiModelChoice>>,
    #[wire(description = "The models the reader's latest chats used, newest first, at most five.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub recent: Option<Vec<AiModelChoice>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(
    description = "Allows a provider, or changes its bounds: both bounds for a provider that reports a cost, neither for one that doesn't. revision is the consent the reader saw, null for a first consent."
)]
pub struct ConsentChange {
    #[serde(default)]
    #[wire(optional, nullable)]
    pub per_task: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub daily: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub revision: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(
    description = "What allowing a reader-key provider means: where the text goes, who pays and, where the provider reports a cost per request, the spend bounds."
)]
pub struct ConsentTerms {
    pub provider: String,
    pub label: String,
    pub recipients: Vec<String>,
    pub data_handling: String,
    pub cost: String,
    #[wire(description = "Where the reader disables or deletes the key. WordPerch can't.")]
    pub keys_page: String,
    #[wire(description = "The provider reports a cost per request, so spend bounds apply")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub metered: Option<bool>,
    #[wire(description = "Where to set a spending limit at a provider that reports no cost per request")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub limits_page: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub currency: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub defaults: Option<SpendBounds>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub consent: Option<SpendConsent>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct IntelligenceChange {
    pub revision: i64,
    pub settings: IntelligencePreferences,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct IntelligencePreferences {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub default_model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub tasks: Option<BTreeMap<String, String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub favorites: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub local_only: Option<bool>,
    #[wire(description = "Use the ordered favorites to rank authorized local models for Automatic.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub rank_favorites: Option<bool>,
    #[wire(
        description = "With the reader's own OpenRouter key, use free models only (#207). While on, a paid endpoint is never chosen."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "true")]
    pub open_router_free_only: Option<bool>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        schema = r#"{"type": ["string", "null"], "default": null, "description": "The :free model the reader chose, or null for their server's choice."}"#
    )]
    pub open_router_free_model: Option<String>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        schema = r#"{"type": ["integer", "null"], "default": null, "description": "When the reader accepted that OpenRouter's free models may keep and use the text they send (#207), in epoch seconds; null until they do or after they withdraw it. While Free models only is on, nothing runs on OpenRouter without it (openrouter_free_consent_required)."}"#
    )]
    pub open_router_free_accepted_at: Option<i64>,
    #[wire(
        description = "The models the reader starred in the chat's model menu (#241), in the order they starred them. Changed only by PUT .../ai/models/favorites; a Settings save keeps them."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_items = 24)]
    pub chat_favorites: Option<Vec<AiModelChoice>>,
    #[wire(
        description = "Turn what the reader marks, writes and asks into notes once they stop reading (#330). A save without it keeps the reader's choice."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "true")]
    pub keep_notes: Option<bool>,
    #[wire(
        description = "Now and then a quiet question about a finished chapter (#385). On unless it is false, and absent until it was chosen. It turns itself off after three in a row without an answer. A save without it keeps the reader's choice."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub ask_about_chapters: Option<bool>,
    #[wire(
        description = "Whether the reader's AI may be asked about a book they add when no source knows it or its place is unclear (#374). Nothing is sent until it is true, and it is absent until they said yes or no. A save without it keeps the reader's choice."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub look_for_books: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct IntelligenceState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub revision: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub settings: Option<IntelligencePreferences>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub models: Option<Vec<ModelOption>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub recent: Option<Vec<ModelReceipt>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub local_state: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub book_private: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub book_revision: Option<i64>,
    #[wire(description = "The reader's own totals. Absent on shared screens.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub usage: Option<UsageSummary>,
    #[wire(
        description = "Matched model evaluations for this reader. Empty on displays or without sufficient evidence."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub reviews: Option<Vec<ModelReview>>,
    #[wire(description = "The authorized model Automatic resolves to before dispatch.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub automatic_model_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ModelReceipt {
    pub id: String,
    pub task: String,
    pub model: String,
    pub destination: String,
    #[wire(
        description = "started, completed, sources, cancelled, failed, refused (the provider didn't run it) or unknown"
    )]
    pub state: String,
    pub time: i64,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub provider: Option<String>,
    #[wire(
        description = "none (this server or a practice sample), allowance (a plan), estimate (provider-estimated credits), confirmed (reported usage) or unknown. A missing cost never means free."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = r#""none""#)]
    pub charge: Option<ModelReceiptCharge>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub input_tokens: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub output_tokens: Option<i64>,
    #[wire(description = "Millionths of currency")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub cost: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub currency: Option<String>,
    #[wire(description = "Set only when the provider answered with a different model")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub requested_model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, schema = r#"{"type": ["string", "null"], "enum": ["not_charged", null]}"#)]
    pub resolution: Option<serde_json::Value>,
    #[wire(description = "The receipt of the answer this one was compared with (#67).")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub compares: Option<String>,
    #[wire(
        description = "Set only for read_aloud, a stretch of listening with a voice service outside this server, where model is the service's name and destination its address (#104)."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub aloud: Option<ReadAloudReceipt>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(
    description = "What a voice service was given to read aloud. It has no book text. The receipt's time is when the first passage was sent."
)]
pub struct ReadAloudReceipt {
    #[wire(description = "The book's title")]
    pub book: String,
    #[wire(description = "Every character sent, including passages sent twice or not played")]
    pub characters: i64,
    #[wire(description = "When the last passage was sent")]
    pub until: i64,
    pub paid_by: PluginPayer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ModelReceiptCharge {
    #[serde(rename = "none")]
    None,
    #[serde(rename = "allowance")]
    Allowance,
    #[serde(rename = "estimate")]
    Estimate,
    #[serde(rename = "confirmed")]
    Confirmed,
    #[serde(rename = "unknown")]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(
    description = "Reviewed task outcomes and measured completion times for a currently available model revision. Usage and cost are tracked separately."
)]
pub struct ModelReview {
    pub model_id: String,
    pub task: String,
    pub pack: String,
    pub cohort: String,
    pub useful: i64,
    pub answerable: i64,
    pub abstained: i64,
    pub cold_p95_ms: i64,
    pub warm_p95_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptResolution {
    #[wire(description = "The reader checked with the provider that an unknown request wasn't charged")]
    pub not_charged: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "Most per request and per day, in millionths of a US dollar.")]
pub struct SpendBounds {
    pub per_task: i64,
    pub daily: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(
    description = "The reader's one-time consent to a provider that sends text off this server on their own key. Bounds are null for a provider that reports no cost per request."
)]
pub struct SpendConsent {
    pub provider: String,
    pub per_task: Option<i64>,
    pub daily: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub currency: Option<String>,
    pub accepted_at: i64,
    pub revision: i64,
}
