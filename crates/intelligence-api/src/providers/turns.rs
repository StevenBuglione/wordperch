use std::sync::Arc;

use wordperch_voice_api::LiveTools;

use super::BoxFuture;
use crate::tasks::model::ToolCall;

pub const SERVER: &str = "wordperch";

pub const TURN_SECONDS: u64 = 600;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    Steps,
    Text,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Used {
    pub call: ToolCall,
    pub spent: Option<Limit>,
}

pub type ToolFn = Arc<dyn Fn(Used) + Send + Sync>;

#[derive(Debug, Clone, Default)]
pub struct Turn {
    pub reader: String,
    pub book: Option<String>,
    pub thread: Option<String>,
    pub id: String,
    pub live: Option<Arc<dyn LiveTools>>,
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
