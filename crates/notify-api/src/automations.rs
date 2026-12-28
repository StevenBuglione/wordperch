use serde::Deserialize;
use serde::Serialize;
use serde_json::Map;
use serde_json::Value;
use std::path::PathBuf;
use wordperch_core::db::Db;
use wordperch_core::utf16;

pub const MARKDOWN: &str = "markdown";

pub const WEBHOOK: &str = "webhook";

pub const READWISE: &str = "readwise";

pub const HOOK: &str = "hook";

#[derive(Debug, Clone)]
pub struct Options {
    pub export_root: Option<PathBuf>,
    pub allow_private: bool,
    pub readwise: String,
}

impl Options {
    pub fn read(var: &impl Fn(&str) -> Option<String>) -> Self {
        let set = |name: &str| var(name).filter(|v| !utf16::is_blank(v));
        Self {
            export_root: set("WORDPERCH_AUTOMATION_EXPORT_DIR").map(|dir| absolute(utf16::trim(&dir))),
            allow_private: var("WORDPERCH_AUTOMATION_ALLOW_PRIVATE").as_deref() == Some("true"),
            readwise: set("WORDPERCH_AUTOMATION_READWISE_URL")
                .map_or_else(|| "https://readwise.io/".into(), |u| utf16::trim(&u).to_owned()),
        }
    }
}

pub fn absolute(dir: &str) -> PathBuf {
    use std::path::Component;
    let path = std::path::absolute(dir).unwrap_or_else(|_| PathBuf::from(dir));
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other @ (Component::Prefix(_) | Component::RootDir | Component::Normal(_)) => out.push(other),
        }
    }
    out
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub id: String,
    pub target: String,
    pub label: String,
    pub events: Vec<String>,
    pub paused: bool,
    pub created_at: i64,
    pub url: Option<String>,
    pub folder: Option<String>,
    pub plugin: Option<String>,
    pub hook: Option<String>,
    pub last: Option<Last>,
    pub waiting: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Last {
    pub state: String,
    pub at: i64,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub target: String,
    pub label: String,
    pub events: Vec<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub folder: Option<String>,
    #[serde(default)]
    pub token: Option<String>,
    #[serde(default)]
    pub plugin: Option<String>,
    #[serde(default)]
    pub hook: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    #[serde(default)]
    pub paused: Option<bool>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub events: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Created {
    pub automation: View,
    pub secret: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Delivery {
    pub event: String,
    pub kind: String,
    pub book_id: String,
    pub happened_at: i64,
    pub state: String,
    pub attempts: i64,
    pub detail: Option<String>,
    pub finished_at: Option<i64>,
    pub next_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Deliveries {
    pub deliveries: Vec<Delivery>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TestResult {
    pub state: String,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Target {
    pub target: String,
    pub label: String,
    pub events: Vec<String>,
    pub available: bool,
    pub reason: Option<String>,
    pub plugin: Option<String>,
    pub hook: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct List {
    pub automations: Vec<View>,
    pub targets: Vec<Target>,
}

#[derive(Debug, Clone)]
pub struct Record {
    pub id: String,
    pub principal: String,
    pub target: String,
    pub label: String,
    pub events: Vec<String>,
    pub config: Map<String, Value>,
    pub paused: bool,
}

impl Record {
    pub fn config(&self, key: &str) -> Option<String> {
        self.config.get(key).and_then(primitive)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Delivered(Option<String>),
    Skipped(String),
    Retry(String, Option<i64>),
    Waits(String),
    Failed(String),
}

impl Outcome {
    pub fn detail(&self) -> Option<&str> {
        match self {
            Self::Delivered(detail) => detail.as_deref(),
            Self::Skipped(detail) | Self::Retry(detail, _) | Self::Waits(detail) | Self::Failed(detail) => Some(detail),
        }
    }

    pub fn state(&self) -> &'static str {
        match self {
            Self::Delivered(_) => "delivered",
            Self::Skipped(_) => "skipped",
            Self::Retry(..) | Self::Waits(_) => "retrying",
            Self::Failed(_) => "failed",
        }
    }
}

pub fn primitive(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Null => Some("null".into()),
        Value::Array(_) | Value::Object(_) => None,
    }
}

#[derive(Debug, Clone)]
pub struct Due {
    pub seq: i64,
    pub automation: String,
    pub event: String,
    pub attempts: i64,
}

#[derive(Debug, Clone)]
pub struct EventRow {
    pub id: String,
    pub principal: String,
    pub kind: String,
    pub book: String,
    pub data: Map<String, Value>,
    pub at: i64,
}

pub trait Automations<D: Db> {
    fn record(db: &D::Conn, id: &str) -> Result<Option<Record>, D::Failure>;
    fn own(db: &D::Conn, principal: &str, id: &str) -> Result<Record, D::Failure>;
    fn list(db: &D::Conn, principal: &str) -> Result<Vec<View>, D::Failure>;
    fn view(db: &D::Conn, principal: &str, id: &str) -> Result<View, D::Failure>;
    fn built_in_targets(options: &Options, vault_ready: bool) -> Vec<Target>;
    fn create(
        db: &D::Conn,
        principal: &str,
        input: &Input,
        options: &Options,
        hooks: &[Target],
        now: i64,
    ) -> Result<Record, D::Failure>;
    fn seal(db: &D::Conn, aead: &wordperch_crypto::tink::Aead, record: &Record, secret: &str)
    -> Result<(), D::Failure>;
    fn secret(db: &D::Conn, aead: &wordperch_crypto::tink::Aead, record: &Record)
    -> Result<Option<String>, D::Failure>;
    fn readwise_token(token: Option<&str>) -> Result<String, D::Failure>;
    fn change(db: &D::Conn, record: &Record, change: &Change, hooks: &[Target], now: i64) -> Result<(), D::Failure>;
    fn delete(db: &D::Conn, principal: &str, id: &str) -> Result<(), D::Failure>;
    fn retry(db: &D::Conn, principal: &str, id: &str, now: i64) -> Result<(), D::Failure>;
    fn deliveries(db: &D::Conn, principal: &str, id: &str) -> Result<Vec<Delivery>, D::Failure>;
    fn prune(db: &D::Conn) -> Result<(), D::Failure>;
    fn due(db: &D::Conn, now: i64, limit: i64, hooks: bool) -> Result<Vec<Due>, D::Failure>;
    fn event_row(db: &D::Conn, id: &str) -> Result<Option<EventRow>, D::Failure>;
    fn jitter() -> f64;
    fn finish(db: &D::Conn, item: &Due, outcome: &Outcome, now: i64, jitter: f64) -> Result<(), D::Failure>;
}
