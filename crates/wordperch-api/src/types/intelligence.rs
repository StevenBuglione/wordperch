//! Wire types first used by the `intelligence` routes.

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
pub struct Binding {
    pub origin: String,
    pub installation: String,
    pub reader: String,
    pub device: String,
    pub key: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct CompanionHandoff {
    #[wire(format = "uuid")]
    pub operation: String,
    pub target: CompanionHandoffTarget,
    #[wire(pattern = "^[0-9]{6}$")]
    pub code: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = r#""waiting""#)]
    pub status: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub answer: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum CompanionHandoffTarget {
    #[serde(rename = "Reader")]
    Reader,
    #[serde(rename = "TV")]
    Tv,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct CompanionRequest {
    #[wire(format = "uuid")]
    pub operation: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct CompanionReview {
    #[wire(format = "uuid")]
    pub operation: String,
    #[wire(pattern = "^[0-9]{6}$")]
    pub code: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub model: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DemoRequest {
    pub device: String,
    pub operation: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DemoResult {
    pub operation: String,
    pub status: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub answer: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = r#""demo""#)]
    pub kind: Option<DemoResultKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum DemoResultKind {
    #[serde(rename = "demo")]
    Demo,
    #[serde(rename = "highlight-practice")]
    HighlightPractice,
    #[serde(rename = "notes-fixture")]
    NotesFixture,
    #[serde(rename = "notes-chatgpt-lab")]
    NotesChatgptLab,
    #[serde(rename = "chatgpt-fixture")]
    ChatgptFixture,
    #[serde(rename = "chatgpt-lab")]
    ChatgptLab,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct Enrollment {
    pub code: String,
    pub public_key: String,
    pub signature: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = r#""demo""#)]
    pub kind: Option<EnrollmentKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum EnrollmentKind {
    #[serde(rename = "demo")]
    Demo,
    #[serde(rename = "highlight-practice")]
    HighlightPractice,
    #[serde(rename = "notes-fixture")]
    NotesFixture,
    #[serde(rename = "notes-chatgpt-lab")]
    NotesChatgptLab,
    #[serde(rename = "chatgpt-fixture")]
    ChatgptFixture,
    #[serde(rename = "chatgpt-lab")]
    ChatgptLab,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct LinkCancellation {
    pub code: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct LinkCode {
    pub code: String,
    pub expires: i64,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub confirmation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = r#""demo""#)]
    pub kind: Option<LinkCodeKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum LinkCodeKind {
    #[serde(rename = "demo")]
    Demo,
    #[serde(rename = "highlight-practice")]
    HighlightPractice,
    #[serde(rename = "notes-fixture")]
    NotesFixture,
    #[serde(rename = "notes-chatgpt-lab")]
    NotesChatgptLab,
    #[serde(rename = "chatgpt-fixture")]
    ChatgptFixture,
    #[serde(rename = "chatgpt-lab")]
    ChatgptLab,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct LinkConfirmation {
    pub code: String,
    pub confirmation: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct LinkedDevice {
    pub id: String,
    pub online: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = r#""demo""#)]
    pub kind: Option<LinkedDeviceKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub choices: Option<Vec<TrialChoice>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub closed: Option<bool>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub handoff: Option<CompanionHandoff>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub trial: Option<DemoResult>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum LinkedDeviceKind {
    #[serde(rename = "demo")]
    Demo,
    #[serde(rename = "highlight-practice")]
    HighlightPractice,
    #[serde(rename = "notes-fixture")]
    NotesFixture,
    #[serde(rename = "notes-chatgpt-lab")]
    NotesChatgptLab,
    #[serde(rename = "chatgpt-fixture")]
    ChatgptFixture,
    #[serde(rename = "chatgpt-lab")]
    ChatgptLab,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PairOffer {
    pub code: String,
    pub origin: String,
    pub installation: String,
    pub reader: String,
    pub expires: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PendingTask {
    pub id: String,
    pub binding: String,
    pub initiator: String,
    pub session: String,
    pub recipe: String,
    pub model: String,
    pub destination: String,
    pub billing: String,
    pub revision: String,
    pub passage: String,
    pub context: String,
    pub expires: i64,
    pub nonce: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeEvent {
    pub device: String,
    pub challenge: String,
    pub action: String,
    pub signature: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub plan: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub result: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeLookup {
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeReply {
    pub status: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub challenge: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub binding: Option<Binding>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub task: Option<PendingTask>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub dispatch: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct TrialRequest {
    pub device: String,
    pub operation: String,
    pub model: String,
    pub kind: TrialRequestKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum TrialRequestKind {
    #[serde(rename = "chatgpt-fixture")]
    ChatgptFixture,
    #[serde(rename = "chatgpt-lab")]
    ChatgptLab,
}
