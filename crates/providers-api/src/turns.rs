use std::sync::Arc;

use wordperch_voice_api::LiveTools;

use serde::Deserialize;
use serde_json::Value;

use wordperch_core::utf16;

use super::BoxFuture;

pub const SERVER: &str = "wordperch";

pub const TURN_SECONDS: u64 = 600;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ToolState {
    #[default]
    Running,
    Done,
    Failed,
    Refused,
}

impl ToolState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Done => "done",
            Self::Failed => "failed",
            Self::Refused => "refused",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "running" => Some(Self::Running),
            "done" => Some(Self::Done),
            "failed" => Some(Self::Failed),
            "refused" => Some(Self::Refused),
            _ => None,
        }
    }
}

impl<'de> Deserialize<'de> for ToolState {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let text = String::deserialize(from)?;
        Self::parse(&text).ok_or_else(|| serde::de::Error::custom("unknown ToolState"))
    }
}

impl From<ToolState> for Value {
    fn from(value: ToolState) -> Self {
        Self::String(value.as_str().to_owned())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolCall {
    pub call_id: String,
    pub tool: String,
    pub label: String,
    #[serde(default)]
    pub input: String,
    #[serde(default)]
    pub state: ToolState,
    #[serde(default)]
    pub result: Option<String>,
    #[serde(default)]
    pub count: Option<i32>,
    #[serde(default)]
    pub chars: Option<i32>,
    #[serde(default)]
    pub seconds: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    Steps,
    Text,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub kind: &'static str,
    pub id: String,
    pub data: Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Used {
    pub call: ToolCall,
    pub spent: Option<Limit>,
    pub card: Option<Card>,
}

pub type ToolFn = Arc<dyn Fn(Used) + Send + Sync>;

#[derive(Debug, Clone, Default)]
pub struct Turn {
    pub reader: String,
    pub book: Option<String>,
    pub thread: Option<String>,
    pub id: String,
    pub live: Option<Arc<dyn LiveTools>>,
    pub drawing: Option<Arc<dyn LiveTools>>,
    pub passage: Option<String>,
    pub spoken: bool,
    pub bare: bool,
    pub result_bytes: Option<u32>,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Opened {
    pub token: String,
    pub names: Vec<String>,
}

impl std::fmt::Debug for Opened {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Opened({})", self.names.len())
    }
}

pub trait Turns: Send + Sync {
    fn open(&self, turn: Turn, used: ToolFn) -> Opened;
    fn renew(&self, token: &str);
    fn close(&self, token: &str);
    fn answer(&self, authorization: String, body: String) -> BoxFuture<'static, (u16, String)>;
}

pub fn one_line(text: &str, max: usize) -> String {
    let mut joined = String::with_capacity(text.len());
    let mut space = false;
    for c in text.chars() {
        if matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r') {
            if !space {
                joined.push(' ');
            }
            space = true;
        } else {
            space = false;
            joined.push(c);
        }
    }
    let joined = utf16::trim(&joined);
    if utf16::utf16_len(joined) <= max {
        joined.to_owned()
    } else {
        format!(
            "{}…",
            utf16::take(joined, max - 1).trim_end_matches(utf16::is_whitespace)
        )
    }
}

pub fn short(call: ToolCall) -> ToolCall {
    ToolCall {
        label: one_line(&call.label, 120),
        input: one_line(&call.input, 160),
        result: call.result.as_deref().map(|r| one_line(r, 160)),
        ..call
    }
}
