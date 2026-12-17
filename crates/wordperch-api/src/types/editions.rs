//! Wire types first used by the `editions` routes.

#![allow(
    unused_imports,
    clippy::wildcard_imports,
    reason = "each area uses the types of the others"
)]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::*;
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct BlockDescriptor {
    pub id: String,
    pub href: String,
    pub spine_index: i64,
    pub start: i64,
    pub end: i64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ChapterCompleteInput {
    pub href: String,
    pub mode: ChapterCompleteInputMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ChapterCompleteInputMode {
    #[serde(rename = "page")]
    Page,
    #[serde(rename = "focus")]
    Focus,
    #[serde(rename = "listen")]
    Listen,
    /// Read on a paired display.
    #[serde(rename = "tv")]
    Tv,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ChapterMarkup {
    pub href: String,
    pub marks: Vec<ReadingMark>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct Checkpoint {
    pub href: String,
    #[wire(minimum = 0)]
    pub offset: i64,
    #[wire(minimum = 1)]
    pub revision: i64,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub saved_by: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub saved_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointRecoveryCode {
    pub code: String,
    pub expires_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointRecoveryInput {
    pub code: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointRecoveryPreview {
    pub source_generation: i64,
    pub href: String,
    pub offset: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointRequest {
    pub href: String,
    #[wire(minimum = 0)]
    pub offset: i64,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub device: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct CompletedChapter {
    pub href: String,
    /// Unix seconds; 0 for a chapter read through before completions were kept
    pub at: i64,
    pub mode: CompletedChapterMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum CompletedChapterMode {
    #[serde(rename = "page")]
    Page,
    #[serde(rename = "focus")]
    Focus,
    #[serde(rename = "listen")]
    Listen,
    #[serde(rename = "tv")]
    Tv,
    #[serde(rename = "coverage")]
    Coverage,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct CompletedChapters {
    pub chapters: Vec<CompletedChapter>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayCommand {
    #[wire(format = "uuid")]
    pub device_id: String,
    #[wire(format = "uuid")]
    pub epoch: String,
    pub revision: i64,
    #[wire(format = "uuid")]
    pub operation_id: String,
    pub href: String,
    pub offset: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayReadingInput {
    #[wire(format = "uuid")]
    pub device_id: String,
    pub href: String,
    pub offset: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayRevision {
    #[wire(format = "uuid")]
    pub epoch: String,
    pub revision: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct EnrichmentEditRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, schema = r#"{"enum": ["private", "shared"]}"#)]
    pub audience: Option<serde_json::Value>,
    pub expected_revision: i64,
    #[wire(format = "uuid")]
    pub operation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub value_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub protected: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub accept_candidate_revision: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct EnrichmentField {
    pub field_key: String,
    #[wire(schema = r#"{"enum": ["private", "shared"]}"#)]
    pub audience: serde_json::Value,
    pub revision: i64,
    #[wire(schema = r#"{"enum": ["source", "generated", "imported", "human"]}"#)]
    pub origin: serde_json::Value,
    pub value_text: String,
    pub quote: String,
    pub quote_href: String,
    pub quote_start: i64,
    pub quote_end: i64,
    pub max_input_spine_index: i64,
    pub max_input_href: String,
    pub max_input_end_utf16: i64,
    pub language: String,
    pub recipe: String,
    pub provider_profile: String,
    pub protected: bool,
    #[wire(schema = r#"{"enum": ["published", "candidate", "review"]}"#)]
    pub review_state: serde_json::Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub pending_candidate_revision: Option<i64>,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct EnrichmentProjection {
    pub edition_id: String,
    pub fields: Vec<EnrichmentField>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ExportLink {
    /// Relative to the server; works once, for five minutes, without a session.
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PdfLayout {
    /// False for a scan: each page is a chapter with no text.
    pub text: bool,
    /// The pixel widths a page can be drawn at.
    pub widths: Vec<i64>,
    pub pages: Vec<PdfPage>,
    /// A comic or manga (#125): each page is a picture and a chapter with no text, `comic-page-0001` and on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub comic: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        schema = r#"{"type": ["string", "null"], "enum": ["ltr", "rtl", null], "description": "Which way a comic's pages are read: right to left when its ComicInfo.xml says Manga=YesAndRightToLeft."}"#
    )]
    pub direction: Option<serde_json::Value>,
    /// The series a comic's ComicInfo.xml names.
    #[serde(default)]
    #[wire(optional, nullable)]
    pub series: Option<String>,
    /// The issue number a comic's ComicInfo.xml gives.
    #[serde(default)]
    #[wire(optional, nullable)]
    pub number: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PdfPage {
    /// In points, as shown (rotation applied).
    pub width: f64,
    pub height: f64,
    /// The chapter this page's text is in.
    pub href: String,
    /// Where the page's text begins in that chapter.
    pub offset: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PdfWord {
    /// Where the word starts in the chapter's text.
    pub start: i64,
    pub end: i64,
    /// The word's box as fractions of the page, from its top left.
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// The word as the chapter's text has it: half of a word broken at a line's end is only its own half.
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PdfWords {
    /// The chapter the page's words are in.
    pub href: String,
    pub words: Vec<PdfWord>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PublicationMetadata {
    pub title: Option<String>,
    pub creators: Vec<String>,
    pub languages: Vec<String>,
    pub publisher: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PublicationMetadataExport {
    #[wire(constant = "wordperch-publication-v1")]
    pub format: serde_json::Value,
    #[wire(pattern = "^[0-9a-f]{64}$")]
    pub source_sha256: String,
    pub text_version: String,
    pub publication: PublicationMetadata,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct QueueStudyPrompt {
    pub href: String,
    pub consent: bool,
    #[wire(format = "uuid")]
    pub operation_id: String,
    /// UTC Unix seconds for one future generation
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub run_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingAck {
    pub sequence: i64,
    pub end: i64,
    pub expires_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingBatch {
    #[wire(format = "uuid")]
    pub epoch: String,
    #[wire(minimum = 1)]
    pub sequence: i64,
    pub end: i64,
    #[wire(format = "uuid")]
    pub operation_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingEvidence {
    pub ranges: Vec<ReadingEvidenceRangesItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(inline)]
pub struct ReadingEvidenceRangesItem {
    pub href: String,
    pub start: i64,
    pub end: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingManifest {
    #[wire(format = "uuid")]
    pub edition_id: String,
    pub source_sha256: String,
    pub text_version: String,
    pub blocks: Vec<BlockDescriptor>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingMark {
    pub start: i64,
    pub end: i64,
    pub kind: ReadingMarkKind,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub level: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub note: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub image: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub alt: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ReadingMarkKind {
    #[serde(rename = "heading")]
    Heading,
    #[serde(rename = "em")]
    Em,
    #[serde(rename = "strong")]
    Strong,
    #[serde(rename = "note")]
    Note,
    #[serde(rename = "figure")]
    Figure,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingWriter {
    #[wire(format = "uuid")]
    pub epoch: String,
    pub offset: i64,
    pub expires_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingWriterInput {
    pub href: String,
    pub offset: i64,
    pub base_revision: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SharedCommand {
    #[wire(format = "uuid")]
    pub epoch: String,
    pub revision: i64,
    #[wire(format = "uuid")]
    pub operation_id: String,
    pub action: SharedCommandAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub offset: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 1)]
    pub observed_end: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 60, maximum = 2400)]
    pub wpm: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum SharedCommandAction {
    #[serde(rename = "play")]
    Play,
    #[serde(rename = "heartbeat")]
    Heartbeat,
    #[serde(rename = "pause")]
    Pause,
    #[serde(rename = "offer")]
    Offer,
    #[serde(rename = "cancel_offer")]
    CancelOffer,
    #[serde(rename = "accept")]
    Accept,
    #[serde(rename = "reclaim")]
    Reclaim,
    #[serde(rename = "finish")]
    Finish,
    #[serde(rename = "next")]
    Next,
    #[serde(rename = "speed")]
    Speed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SharedReply {
    pub accepted_revision: i64,
    pub snapshot: SharedSnapshot,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SharedSnapshot {
    #[wire(format = "uuid")]
    pub session_id: String,
    #[wire(format = "uuid")]
    pub device_id: String,
    pub title: String,
    pub href: String,
    pub offset: i64,
    #[wire(minimum = 60, maximum = 2400)]
    pub wpm: i64,
    pub playing: bool,
    pub started_at: i64,
    pub writer: SharedSnapshotWriter,
    #[wire(format = "uuid")]
    pub epoch: String,
    pub revision: i64,
    pub pending: Option<SharedSnapshotPending>,
    pub lease_until: i64,
    pub server_time: i64,
    pub has_next: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum SharedSnapshotPending {
    #[serde(rename = "web")]
    Web,
    #[serde(rename = "tv")]
    Tv,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum SharedSnapshotWriter {
    #[serde(rename = "web")]
    Web,
    #[serde(rename = "tv")]
    Tv,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SharedStart {
    #[wire(format = "uuid")]
    pub device_id: String,
    pub href: String,
    pub offset: i64,
    #[wire(minimum = 60, maximum = 2400)]
    pub wpm: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SharedText {
    #[wire(format = "uuid")]
    pub session_id: String,
    pub href: String,
    pub text: String,
    #[wire(pattern = "^[0-9a-f]{64}$")]
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct StaleCheckpoint {
    pub code: String,
    pub current: Option<Checkpoint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct StudyJobStatus {
    #[wire(format = "uuid")]
    pub id: String,
    #[wire(schema = r#"{"enum": ["queued", "running", "succeeded", "failed", "cancelled"]}"#)]
    pub state: serde_json::Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub result: Option<StudyPrompt>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub run_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(transparent)]
#[wire(
    schema = r##"{"allOf": [{"$ref": "#/components/schemas/StudyPrompt"}, {"type": "object", "required": ["id", "createdAt"], "properties": {"id": {"type": "string", "format": "uuid"}, "createdAt": {"type": "integer"}, "revision": {"type": "integer"}, "reflection": {"type": "string"}}}]}"##
)]
pub struct StudyNote(pub serde_json::Value);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct StudyNoteChange {
    pub revision: i64,
    #[wire(format = "uuid")]
    pub operation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 1800)]
    pub reflection: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub restore_revision: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct StudyNoteInput {
    #[wire(format = "uuid")]
    pub job_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct StudyNoteRevision {
    pub revision: i64,
    pub reflection: String,
    pub created_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub restored_from: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct StudyPrompt {
    pub question: String,
    pub quote: String,
    pub href: String,
    pub start: i64,
    pub end: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct StudyPromptRequest {
    pub href: String,
    pub consent: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct TextBlock {
    pub descriptor: BlockDescriptor,
    pub text: String,
}
