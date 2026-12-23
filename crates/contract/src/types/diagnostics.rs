use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum DeviceReportKind {
    Error,
    Crash,
    Hang,
    MemoryStop,
    Frames,
    Request,
    Start,
    BookOpen,
    Voice,
    Action,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum DeviceActionKind {
    Opened,
    Closed,
    Tapped,
    Requested,
    Searched,
    Spoke,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeviceReportApp {
    #[wire(description = "ios, android, web, tv, macos, linux or windows")]
    #[wire(max_length = 20)]
    pub platform: String,
    #[wire(max_length = 40)]
    pub version: String,
    #[serde(default)]
    #[wire(optional, nullable, max_length = 40, description = "The system's version")]
    pub system: Option<String>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        max_length = 40,
        description = "The model's identifier, such as iPhone17,1. Never the name its owner gave it."
    )]
    pub model: Option<String>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeviceReport {
    #[wire(
        description = "error, crash and hang need errorType or stack; frames needs shown, slow, frozen and longestMs; request needs route and durationMs, and status when there was an answer; start and bookOpen need durationMs; action needs action and is kept only in development mode"
    )]
    pub kind: DeviceReportKind,
    #[wire(minimum = 0, description = "When it happened, in Unix milliseconds")]
    pub at: i64,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        max_length = 32,
        description = "The trace id the app sent in traceparent, 32 lower-case hexadecimal digits"
    )]
    pub trace: Option<String>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        max_length = 16,
        description = "The app's own span in that trace"
    )]
    pub span: Option<String>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        max_length = 40,
        description = "One of WordPerch's screen names, such as reader or library; anything else is kept as other"
    )]
    pub screen: Option<String>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        max_length = 120,
        description = "The error's type, such as StateError or SIGSEGV. Never its message."
    )]
    pub error_type: Option<String>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        max_items = 64,
        description = "Stack frames, the innermost first. Lines that aren't code places are dropped."
    )]
    pub stack: Option<Vec<String>>,
    #[serde(default)]
    #[wire(optional, nullable, minimum = 0)]
    pub duration_ms: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, minimum = 0, description = "Frames shown")]
    pub shown: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, minimum = 0, description = "Frames that missed their time")]
    pub slow: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, minimum = 0, description = "Frames that took 700 ms or longer")]
    pub frozen: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, minimum = 0)]
    pub longest_ms: Option<i64>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        max_length = 200,
        description = "The route's template, such as /api/v2/books/{id}, never the address with its ids"
    )]
    pub route: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable, minimum = 100, maximum = 599)]
    pub status: Option<i64>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        minimum = 0,
        description = "Live voice: how long connecting took"
    )]
    pub connect_ms: Option<i64>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        minimum = 0,
        description = "Live voice: how long until the first sound"
    )]
    pub first_sound_ms: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, minimum = 0, description = "Live voice: times the sound ran out")]
    pub dropouts: Option<i64>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        minimum = 0,
        description = "Live voice: times the sound moved to another speaker or headset"
    )]
    pub route_changes: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, description = "Development mode only")]
    pub action: Option<DeviceActionKind>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        max_length = 80,
        description = "Development mode only: the control's name in the code"
    )]
    pub target: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable, max_length = 64, description = "Development mode only")]
    pub book: Option<String>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        max_length = 16384,
        description = "Development mode only: the error's message, what was searched for or what was said"
    )]
    pub text: Option<String>,
}

impl std::fmt::Debug for DeviceReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeviceReport")
            .field("kind", &self.kind)
            .field("at", &self.at)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeviceReports {
    #[wire(
        min_length = 8,
        max_length = 64,
        description = "A random id for this batch. Sending the same batch again records nothing new."
    )]
    pub batch: String,
    pub app: DeviceReportApp,
    #[wire(max_items = 200)]
    pub entries: Vec<DeviceReport>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DeviceReportsTaken {
    #[wire(
        description = "False when the server is short of disk space or the device has sent its share for the day. The device drops the batch either way."
    )]
    pub recorded: bool,
    #[wire(description = "Whether this account is in development mode, so the device may send the detail")]
    pub development: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DevelopmentMode {
    pub on: bool,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        description = "When it ends by itself, in Unix milliseconds; null while it is off or has no end"
    )]
    pub until: Option<i64>,
    #[wire(description = "Whether the server's own start-up setting keeps it on, so an app can't turn it off")]
    pub fixed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderDiagnostics {
    pub development: DevelopmentMode,
    #[wire(
        minimum = 0,
        description = "Records from this account's devices, which hold no reading content"
    )]
    pub everyday_records: i64,
    #[wire(
        minimum = 0,
        description = "Records from development mode, which hold what the account read, asked and was told"
    )]
    pub development_records: i64,
    #[serde(default)]
    #[wire(optional, nullable, description = "The oldest record, in Unix milliseconds")]
    pub oldest: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ServerProblem {
    #[wire(description = "Asks for the problem's detail; it changes when the problem happens again")]
    pub id: i64,
    #[wire(description = "What happened, in one plain English sentence without codes")]
    pub text: String,
    #[wire(
        description = "What kind of record it is, such as request, job, plugin, library, turn, panic, device_crash or device_error; more may follow"
    )]
    pub kind: String,
    #[wire(description = "warn, error or info")]
    pub severity: String,
    #[wire(minimum = 1)]
    pub count: i64,
    #[wire(description = "In Unix milliseconds")]
    pub first: i64,
    #[wire(description = "In Unix milliseconds")]
    pub last: i64,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        description = "The device it happened on, or null for the server itself"
    )]
    pub device: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable, description = "Whose device it is")]
    pub reader: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ProblemCode {
    #[wire(description = "The kind of record, what it was about and the reason, for whoever fixes it")]
    pub code: String,
    #[wire(minimum = 1)]
    pub count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ProblemStep {
    #[wire(description = "In Unix milliseconds")]
    pub at: i64,
    #[wire(description = "What happened, in one plain English sentence without codes")]
    pub text: String,
    pub code: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ServerProblemDetail {
    pub problem: ServerProblem,
    #[wire(description = "Every technical code behind the sentence, the latest first")]
    pub codes: Vec<ProblemCode>,
    #[wire(description = "The places in the code where it last happened, the innermost first")]
    pub places: Vec<String>,
    #[serde(default)]
    #[wire(optional, nullable, description = "The app's version when it last happened")]
    pub app_version: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable, description = "The device's system and its version")]
    pub system: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable, description = "The device's model")]
    pub model: Option<String>,
    #[wire(description = "The server's version when it last happened")]
    pub server_version: String,
    #[wire(
        description = "What everyday records hold from the half hour before it last happened, the oldest first. It holds no reading content."
    )]
    pub before: Vec<ProblemStep>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ServerTiming {
    #[wire(description = "What was timed, by its OpenTelemetry name")]
    pub metric: String,
    #[wire(description = "Which route, job, plugin call or AI task")]
    pub what: String,
    #[wire(minimum = 0)]
    pub count: i64,
    #[wire(minimum = 0)]
    pub failed: i64,
    #[wire(minimum = 0)]
    pub average_ms: i64,
    #[wire(minimum = 0)]
    pub longest_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct TelemetryCollector {
    pub address: String,
    pub has_key: bool,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        description = "When it last took what the server sent, in Unix milliseconds"
    )]
    pub sent_at: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, description = "Why the last try failed, or null when it worked")]
    pub problem: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ServerDiagnostics {
    #[wire(description = "The newest first")]
    pub problems: Vec<ServerProblem>,
    #[wire(description = "Where the time goes, the most first")]
    pub timings: Vec<ServerTiming>,
    #[wire(minimum = 0)]
    pub records: i64,
    #[wire(minimum = 0)]
    pub bytes: i64,
    #[wire(description = "Whether recording waits because the disk is nearly full")]
    pub paused: bool,
    #[wire(description = "The names of the readers whose account is in development mode")]
    pub development_readers: Vec<String>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        description = "The owner's own OpenTelemetry collector; null while nothing is sent anywhere"
    )]
    pub collector: Option<TelemetryCollector>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TelemetryCollectorInput {
    #[wire(
        min_length = 1,
        max_length = 500,
        description = "The base address of an OpenTelemetry collector that takes OTLP over HTTP as JSON. Plain http works only on the home network."
    )]
    pub address: String,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        max_length = 4096,
        description = "Sent as a bearer token when set"
    )]
    pub key: Option<String>,
}

impl std::fmt::Debug for TelemetryCollectorInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TelemetryCollectorInput").finish_non_exhaustive()
    }
}
