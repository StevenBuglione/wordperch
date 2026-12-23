use std::sync::Arc;

use crate::agent::Pending;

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

pub trait LiveTools: std::fmt::Debug + Send + Sync {
    fn offered(&self) -> Vec<LiveTool>;
    fn call(&self, name: &str, arguments: &str) -> Result<String, Unmet>;
    fn opened(&self, chapter: i64);
    fn thought(&self, _text: &str, _summary: bool) {}
    fn used(&self, _step: &str) {}
    fn question(&self) -> Pending<'static, Option<Asked>> {
        Box::pin(async { None })
    }
}

#[derive(Debug, Clone)]
pub struct Behind {
    pub book: Option<String>,
    pub thread: Option<String>,
    pub id: String,
    pub tools: Arc<dyn LiveTools>,
}
