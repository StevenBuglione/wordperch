use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct Challenge {
    pub kind: String,
    pub prompt: String,
    pub options: Vec<String>,
    pub correct: Vec<i64>,
    pub source: i64,
    pub why: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub ai: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ChapterDebrief {
    pub chapter: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub moments: Option<Vec<DebriefMoment>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub met: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub notes: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DebriefMoment {
    pub kind: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "On a moment of kind note only: what the reader wrote, shortened, or nothing where they only highlighted."
    )]
    pub written: Option<String>,
    pub quote: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The quote as a reader should see it, when that differs from the book's own letters: an opening in small capitals in normal letters, or an ellipsis where it begins inside a sentence."
    )]
    pub shown: Option<String>,
    pub href: String,
    pub start: i64,
    pub end: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub names: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreparedStudy {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub supports_saving: Option<bool>,
    pub operation_id: String,
    pub preparation_id: String,
    pub expires_at: i64,
    pub task: String,
    pub recipient: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub model: Option<String>,
    pub destination: String,
    pub billing: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub through_chapter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub excerpts: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub includes_note_body: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub needs: Option<Vec<String>>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub preview: Option<StudyPage>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub model_id: Option<String>,
    #[wire(description = "Attribution for a cache hit with no new inference.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub cached_model: Option<TrialChoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub comparison_allowed: Option<bool>,
    #[wire(
        description = "Completed operation for the same session, book, recipe and passages. Requires an explicit second model."
    )]
    #[serde(default)]
    #[wire(optional, nullable, format = "uuid")]
    pub compare_to: Option<String>,
    #[wire(
        description = "What a comparison on the reader's own account may cost them, shown before anything is sent (#67)."
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub cost: Option<StudyCost>,
    #[wire(
        description = "Only for a comparison the reader pays for. The run carries it back once they confirmed its cost; without it nothing is sent (#67)."
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub confirmation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct RecapBoundary {
    #[wire(minimum = 1)]
    pub from: i64,
    #[wire(minimum = 1)]
    pub to: i64,
    #[wire(description = "The closing chapter's own title, when its heading has one.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "What a recap may cover, from the reader's own completions. No model is asked.")]
pub struct RecapScopes {
    #[wire(description = "The confirmed chapter. Null when nothing is confirmed yet.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub up_to: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub current: Option<RecapBoundary>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub since: Option<RecapBoundary>,
    #[wire(description = "People named at least twice so far, most often first.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_items = 8)]
    pub people: Option<Vec<String>>,
    #[wire(
        description = "False when the book prints no chapter numbers. The numbers here then only tell its chapters apart and are never shown."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub numbered: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct StudyBlock {
    pub kind: String,
    pub sources: Vec<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub ai: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(description = "What a comparison on the reader's own account may cost, in millionths of currency (#67).")]
pub struct StudyCost {
    #[serde(default)]
    #[wire(optional, nullable)]
    pub currency: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable, minimum = 0)]
    pub estimate: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, exclusive_minimum = 0)]
    pub ceiling: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub free: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct StudyPage {
    pub mode: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub up_to: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub chapter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub sources: Option<Vec<StudySource>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub blocks: Option<Vec<StudyBlock>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub questions: Option<Vec<Challenge>>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub session: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub results: Option<Vec<bool>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub record: Option<StudyRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub preparing: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub cached: Option<bool>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub message: Option<String>,
    #[wire(description = "What `message` says, for an app that words it in the reader's language.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub code: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub requested: Option<i64>,
    #[wire(description = "The first chapter a scoped recap covers. Every source lies at or after it.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub from: Option<i64>,
    #[wire(description = "The person a recap follows. Every source quote names them.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub person: Option<String>,
    #[wire(
        description = "Generated recap lines left out because no cited passage supports them. Their text is never sent."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0, default = "0")]
    pub withheld: Option<i64>,
    #[wire(
        description = "False when the book prints no chapter numbers. The numbers here then only tell its chapters apart and are never shown."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub numbered: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct StudyRecord {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub complete: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub correct: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub attempts: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub weak: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub recent: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub pending: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub total: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(
    description = "Study only confirmed reading. For grade send session, index and numeric picks. Free text stays on the client. A new quiz replaces an active one only with restart."
)]
pub struct StudyRequest {
    #[serde(default)]
    #[wire(optional, nullable)]
    pub choice: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable, format = "uuid")]
    pub operation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, schema = r#"{"enum": ["explain", "recap", "quiz", "grade", "progress"]}"#)]
    pub mode: Option<serde_json::Value>,
    #[serde(default)]
    #[wire(optional, nullable, minimum = 1)]
    pub chapter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, schema = r#"{"enum": ["quick", "standard", "deep"]}"#)]
    pub depth: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 1, maximum = 10)]
    pub count: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub note_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        schema = r#"{"enum": ["meaning", "simple", "context", "people", "reason", "analogy", "terms"]}"#
    )]
    pub lens: Option<serde_json::Value>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub session: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub index: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_items = 8)]
    pub picks: Option<Vec<i64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub restart: Option<bool>,
    #[wire(
        description = "Resume the existing authorized quiz only. Requires quiz mode, source choice, no restart, chapter, note or comparison. A missing round returns a conflict without generating questions."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub resume_only: Option<bool>,
    #[wire(
        description = "Completed operation for the same session, book, recipe and passages. Requires an explicit second model."
    )]
    #[serde(default)]
    #[wire(optional, nullable, format = "uuid")]
    pub compare_to: Option<String>,
    #[wire(
        description = "Recap only, without chapter or note: the first chapter to cover, up to the confirmed position. A value past that position returns the source view with no passages."
    )]
    #[serde(default)]
    #[wire(optional, nullable, minimum = 1)]
    pub from: Option<i64>,
    #[wire(
        description = "Recap only, without chapter or note: keep passages that name this person as a whole word, in the book's order."
    )]
    #[serde(default)]
    #[wire(optional, nullable, max_length = 64)]
    pub person: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StudyRun {
    pub operation_id: String,
    pub preparation_id: String,
    #[wire(
        description = "The prepared comparison's confirmation, sent only after the reader confirmed its cost (#67)."
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub confirmation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StudySave {
    #[wire(format = "uuid")]
    pub operation_id: String,
    #[wire(minimum = 0, maximum = 35)]
    pub block: i64,
    pub format: StudySaveFormat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum StudySaveFormat {
    #[serde(rename = "note")]
    Note,
    #[serde(rename = "card")]
    Card,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct StudySource {
    pub chapter: i64,
    pub href: String,
    pub start: i64,
    pub end: i64,
    pub quote: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub names: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub highlighted: Option<bool>,
    #[wire(description = "The chapter's name, when the book prints no number for it.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub chapter_title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct TrialChoice {
    pub id: String,
    pub label: String,
}

pub(in crate::types) fn register(registry: &mut crate::wire::Registry) {
    registry.include::<PreparedStudy>();
    registry.include::<StudyBlock>();
    registry.include::<StudyCost>();
    registry.include::<StudyPage>();
    registry.include::<StudyRecord>();
    registry.include::<StudyRequest>();
    registry.include::<StudyRun>();
    registry.include::<StudySave>();
    registry.include::<StudySource>();
}
