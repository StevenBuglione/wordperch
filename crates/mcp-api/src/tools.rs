use serde_json::Value;
use serde_json::json;
use wordperch_core::db::Db;

pub const AGENT_PASSAGE_CHARS: i32 = 2_000;

pub const AGENT_BOOK_CHARS: i32 = 12_000;

pub const AGENT_RECAP_CHARS: i32 = 6_000;

pub const CHAPTER_CHARS: i32 = 12_000;

pub const MESSAGE_CHARS: i32 = 8_000;

pub const KINDS: [&str; 4] = ["interest", "view", "question", "settled"];

pub const LINE_KINDS: [&str; 9] = [
    "text", "heading", "list", "numbered", "todo", "callout", "question", "quote", "picture",
];

pub const PAGE_KINDS: [&str; 5] = ["page", "idea", "person", "question", "story"];

pub const PASSAGE_TOOL: &str = "read_passage";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tool {
    pub name: &'static str,
    pub title: &'static str,
    pub description: String,
    pub write: bool,
    pub schema: Value,
    pub idempotent: bool,
    pub removes: bool,
}

impl Tool {
    pub fn properties(&self) -> Vec<&str> {
        self.schema
            .get("properties")
            .and_then(Value::as_object)
            .map_or_else(Vec::new, |p| p.keys().map(String::as_str).collect())
    }

    pub fn listed(&self) -> Value {
        json!({
            "name": self.name,
            "title": self.title,
            "description": self.description,
            "inputSchema": self.schema,
            "annotations": {
                "title": self.title,
                "readOnlyHint": !self.write,
                "destructiveHint": self.removes,
                "idempotentHint": self.idempotent,
                "openWorldHint": false,
            },
        })
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one independent thing the turn may use"
)]
pub struct Offers {
    pub nothing: bool,
    pub book: bool,
    pub acts: bool,
    pub chats: bool,
    pub passage: bool,
    pub project: bool,
    pub pages: bool,
    pub helpers: bool,
}

pub trait Tools<D: Db> {
    fn explain(reason: &str) -> String;

    fn turn_names(offers: Offers) -> Vec<&'static str>;

    fn turn_title(name: &str) -> &'static str;
}
