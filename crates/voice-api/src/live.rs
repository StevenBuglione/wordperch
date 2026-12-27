use std::sync::Arc;

use crate::agent::Pending;

pub const GO_ON: &str = "go_on_reading";
pub const FINISH: &str = "end_conversation";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveTool {
    pub name: &'static str,
    pub title: &'static str,
    pub description: String,
    pub schema: String,
    pub changes: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unmet {
    pub reason: &'static str,
    pub words: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub thread: String,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpenPage {
    pub page: String,
    pub block: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Said {
    pub now: String,
    pub before: String,
    pub question: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wrote {
    pub page: String,
    pub change: String,
    pub revision: i64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Sight {
    #[default]
    Unknown,
    Showing,
    Above,
    Below,
}

pub trait LiveTools: std::fmt::Debug + Send + Sync {
    fn offered(&self) -> Vec<LiveTool>;
    fn call(&self, name: &str, arguments: &str) -> Result<String, Unmet>;
    fn opened(&self, chapter: i64);
    fn thought(&self, _text: &str, _summary: bool) {}
    fn used(&self, _step: &str) {}
    fn cards(&self) -> bool {
        false
    }
    fn card(&self, _card: &str) {}
    fn question(&self) -> Pending<'static, Option<Asked>> {
        Box::pin(async { None })
    }
    fn page(&self) -> Option<OpenPage> {
        None
    }
    fn said(&self) -> Pending<'static, Said> {
        Box::pin(async { Said::default() })
    }
    fn wrote(&self, _wrote: Wrote) -> Pending<'static, Sight> {
        Box::pin(async { Sight::Unknown })
    }
    fn picture(&self, _name: &str) -> Option<String> {
        None
    }
}

#[derive(Debug, Clone)]
pub struct Behind {
    pub book: Option<String>,
    pub thread: Option<String>,
    pub id: String,
    pub tools: Arc<dyn LiveTools>,
}

#[cfg(test)]
mod tests;
