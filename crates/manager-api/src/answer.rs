use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::agent::{AgentAccess, Forgotten, ServerReply};
use crate::checkup::{Checkup, Logs};
use crate::problem::Problem;
use crate::setup::{Need, SetupFile, SetupState};
use crate::step::{Kind, Progress, Step};

pub(crate) const FORMAT: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub name: String,
    pub version: String,
    pub build: u32,
    pub commit: String,
    pub local_build: bool,
}

impl Release {
    pub fn words(&self) -> String {
        let local = if self.local_build { ", a local build" } else { "" };
        format!("WordPerch {} (build {}{local})", self.version, self.build)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Installed,
    AlreadyInstalled,
    Updated,
    AlreadyCurrent,
    WentBack,
    TookOver,
    GaveBack,
    Started,
    AlreadyRunning,
    Stopped,
    AlreadyStopped,
    Uninstalled,
    NothingInstalled,
    Planned,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct KeptWrites {
    pub folder: String,
    pub file: Option<String>,
    pub writes: Option<u64>,
    pub add_back: Option<String>,
    #[serde(default)]
    pub brought: Option<u64>,
    #[serde(default)]
    pub left_out: Vec<String>,
    #[serde(default)]
    pub tvs_signed_out: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub message: String,
    pub fix: Option<String>,
    pub needs_person: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub outcome: Outcome,
    pub folder: String,
    pub address: Option<String>,
    pub from: Option<Release>,
    pub to: Option<Release>,
    pub kept: Option<KeptWrites>,
    pub plan: Vec<String>,
    pub notes: Vec<Note>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Service {
    Running,
    Starting,
    Stopped,
    Failed,
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Operation {
    pub kind: Kind,
    pub step: Step,
    pub finished: bool,
    pub from: Option<Release>,
    pub to: Release,
    pub started_at: i64,
    pub problem: Option<Problem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub installed: bool,
    pub folder: String,
    pub address: Option<String>,
    pub release: Option<Release>,
    pub service: Service,
    pub ready: bool,
    pub starts_with_computer: bool,
    pub previous: Option<Release>,
    pub went_back_from: Option<Release>,
    #[schemars(description = "The folder of the server from before the manager, while this one has its place.")]
    pub took_over: Option<String>,
    pub operation: Option<Operation>,
    pub notes: Vec<Note>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Updates {
    #[schemars(
        description = "The folder or the address of releases that new versions come from. Null while someone updates by hand, from a file."
    )]
    pub folder: Option<String>,
    #[schemars(description = "The newest signed version there that this server can move to.")]
    pub newer: Option<Release>,
    #[schemars(description = "What that version brings, from its own release notes.")]
    pub whats_new: Vec<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Connection {
    #[schemars(
        description = "Opens the server. While needsOwner is true it holds a one-time code: never log or save it."
    )]
    pub link: String,
    pub needs_owner: bool,
    pub expires_at: Option<i64>,
    #[schemars(description = "Whether the phone app can read the link, so that a QR code of it is worth showing.")]
    pub phone: bool,
    pub notes: Vec<Note>,
}

impl fmt::Debug for Connection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Connection")
            .field("needs_owner", &self.needs_owner)
            .field("expires_at", &self.expires_at)
            .field("phone", &self.phone)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
#[expect(clippy::large_enum_variant, reason = "one answer is made for each command")]
pub enum Result {
    Status(Status),
    Setup(SetupState),
    Connection(Connection),
    Agent(AgentAccess),
    Reply(ServerReply),
    Forgotten(Forgotten),
    Checkup(Checkup),
    Logs(Logs),
    Updates(Updates),
    Change(Change),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    pub format: u32,
    pub command: String,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Result>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<Problem>,
}

impl Answer {
    pub fn done(command: &str, result: Result) -> Self {
        Self {
            format: FORMAT,
            command: command.to_owned(),
            ok: true,
            result: Some(result),
            problem: None,
        }
    }

    pub fn failed(command: &str, problem: Problem) -> Self {
        Self {
            format: FORMAT,
            command: command.to_owned(),
            ok: false,
            result: None,
            problem: Some(problem),
        }
    }
}

#[derive(JsonSchema)]
#[serde(untagged)]
#[expect(dead_code, reason = "only its schema is used")]
#[expect(clippy::large_enum_variant, reason = "only its schema is used")]
enum Printed {
    Answer(Answer),
    Progress(Progress),
    Person(Asked),
    SetupFile(SetupFile),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Asked {
    pub person: Need,
}

pub fn schema() -> serde_json::Value {
    let mut schema = schemars::schema_for!(Printed);
    schema.insert("title".to_owned(), "What wordperch prints with --json".into());
    schema.insert(
        "description".to_owned(),
        "An Answer is the one document on standard output. Progress, and Asked while setup waits for a person, go to standard error, one document per line. SetupFile is what `wordperch setup --config` reads."
            .into(),
    );
    schema.to_value()
}
