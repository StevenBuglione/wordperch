use std::sync::Arc;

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

pub trait LiveTools: std::fmt::Debug + Send + Sync {
    fn offered(&self) -> Vec<LiveTool>;
    fn call(&self, name: &str, arguments: &str) -> Result<String, Unmet>;
    fn used(&self, tool: &str, input: &str);
}

#[derive(Debug, Clone)]
pub struct Behind {
    pub book: Option<String>,
    pub thread: Option<String>,
    pub id: String,
    pub tools: Arc<dyn LiveTools>,
}
