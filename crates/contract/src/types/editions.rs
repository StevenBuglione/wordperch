mod shared;

pub use shared::{
    SharedCommand, SharedCommandAction, SharedReply, SharedSnapshot, SharedSnapshotPending, SharedSnapshotWriter,
    SharedStart, SharedText,
};

use serde::{Deserialize, Serialize};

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
    #[wire(description = "Read on a paired display.")]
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
    #[wire(description = "0 when a device opens at the library's place and the reader has saved none here yet.")]
    #[wire(minimum = 0)]
    pub revision: i64,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub saved_by: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub saved_at: Option<i64>,
    #[wire(description = "True when the reader has saved no place here and this one comes from their library.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub estimate: Option<bool>,
    #[wire(description = "A newer place in the reader's library, further from this one than it could be wrong by.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub library: Option<LibraryPlace>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct LibraryPlace {
    #[wire(description = "The library's name, such as Kavita.")]
    pub name: String,
    pub href: String,
    #[wire(minimum = 0)]
    pub offset: i64,
    #[wire(minimum = 0, maximum = 100)]
    pub progress_percent: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 200)]
    pub chapter_title: Option<String>,
    #[wire(description = "Unix seconds of the last reading there.")]
    pub read_at: i64,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointRecoveryCode {
    pub code: String,
    pub expires_at: i64,
}

impl std::fmt::Debug for CheckpointRecoveryCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CheckpointRecoveryCode").finish_non_exhaustive()
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointRecoveryInput {
    pub code: String,
}

impl std::fmt::Debug for CheckpointRecoveryInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CheckpointRecoveryInput").finish_non_exhaustive()
    }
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
    #[wire(description = "Unix seconds; 0 for a chapter read through before completions were kept")]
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
    #[serde(default)]
    #[wire(optional, nullable)]
    pub value_text: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub protected: Option<bool>,
    #[serde(default)]
    #[wire(optional, nullable)]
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
    #[serde(default)]
    #[wire(optional, nullable)]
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
    #[wire(description = "Relative to the server; works once, for five minutes, without a session.")]
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PdfLayout {
    #[wire(description = "False for a scan: each page is a chapter with no text.")]
    pub text: bool,
    #[wire(description = "The pixel widths a page can be drawn at.")]
    pub widths: Vec<i64>,
    pub pages: Vec<PdfPage>,
    #[wire(
        description = "A comic or manga (#125): each page is a picture and a chapter with no text, `comic-page-0001` and on."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub comic: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        schema = r#"{"type": ["string", "null"], "enum": ["ltr", "rtl", null], "description": "Which way a comic's pages are read: right to left when its ComicInfo.xml says Manga=YesAndRightToLeft."}"#
    )]
    pub direction: Option<serde_json::Value>,
    #[wire(description = "The series a comic's ComicInfo.xml names.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub series: Option<String>,
    #[wire(description = "The issue number a comic's ComicInfo.xml gives.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub number: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PdfPage {
    #[wire(description = "In points, as shown (rotation applied).")]
    pub width: f64,
    pub height: f64,
    #[wire(description = "The chapter this page's text is in.")]
    pub href: String,
    #[wire(description = "Where the page's text begins in that chapter.")]
    pub offset: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PdfWord {
    #[wire(description = "Where the word starts in the chapter's text.")]
    pub start: i64,
    pub end: i64,
    #[wire(description = "The word's box as fractions of the page, from its top left.")]
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    #[wire(
        description = "The word as the chapter's text has it: half of a word broken at a line's end is only its own half."
    )]
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PdfWords {
    #[wire(description = "The chapter the page's words are in.")]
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
    #[wire(description = "An epigraph that opens a chapter, as an EPUB marks it or an FB2 gives it.")]
    #[serde(rename = "epigraph")]
    Epigraph,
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
    #[serde(default)]
    #[wire(optional, nullable)]
    pub result: Option<StudyPrompt>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub reason: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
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
    #[serde(default)]
    #[wire(optional, nullable, max_length = 1800)]
    pub reflection: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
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
    #[serde(default)]
    #[wire(optional, nullable)]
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
pub struct TextBlock {
    pub descriptor: BlockDescriptor,
    pub text: String,
}

pub(super) fn register(registry: &mut crate::wire::Registry) {
    registry.include::<BlockDescriptor>();
    registry.include::<ChapterCompleteInput>();
    registry.include::<ChapterMarkup>();
    registry.include::<Checkpoint>();
    registry.include::<CheckpointRecoveryCode>();
    registry.include::<CheckpointRecoveryInput>();
    registry.include::<CheckpointRecoveryPreview>();
    registry.include::<CheckpointRequest>();
    registry.include::<CompletedChapter>();
    registry.include::<CompletedChapters>();
    registry.include::<DisplayCommand>();
    registry.include::<DisplayReadingInput>();
    registry.include::<DisplayRevision>();
    registry.include::<EnrichmentEditRequest>();
    registry.include::<EnrichmentField>();
    registry.include::<EnrichmentProjection>();
    registry.include::<ExportLink>();
    registry.include::<PdfLayout>();
    registry.include::<PdfPage>();
    registry.include::<PdfWord>();
    registry.include::<PdfWords>();
    registry.include::<PublicationMetadata>();
    registry.include::<PublicationMetadataExport>();
    registry.include::<ReadingAck>();
    registry.include::<ReadingBatch>();
    registry.include::<ReadingEvidence>();
    registry.include::<ReadingManifest>();
    registry.include::<ReadingMark>();
    registry.include::<ReadingWriter>();
    registry.include::<ReadingWriterInput>();
    registry.include::<StaleCheckpoint>();
    registry.include::<StudyJobStatus>();
    registry.include::<StudyNote>();
    registry.include::<StudyNoteChange>();
    registry.include::<StudyNoteInput>();
    registry.include::<StudyNoteRevision>();
    registry.include::<StudyPrompt>();
    registry.include::<TextBlock>();
}
