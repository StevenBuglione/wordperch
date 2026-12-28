use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};
use wordperch_providers_api::BoxFuture;
use wordperch_providers_api::turns::{Opened, ToolFn, Turn, Turns};

const TOKEN: &str = "wpt_qualificationqualificationqualificationqual";
const NAMES: [&str; 2] = ["search_book", "read_conversation"];

#[derive(Debug, Default)]
pub(crate) struct Tools {
    listed: AtomicBool,
}

impl Tools {
    pub(crate) fn listed(&self) -> bool {
        self.listed.load(Ordering::Acquire)
    }
}

fn result(asked: &Value) -> Value {
    match asked["method"].as_str() {
        Some("initialize") => json!({
            "protocolVersion": asked.pointer("/params/protocolVersion"),
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "wordperch", "version": "1"},
        }),
        Some("tools/list") => {
            let tools = NAMES.map(|name| json!({"name": name, "description": name, "inputSchema": {"type": "object"}}));
            json!({"tools": tools})
        }
        Some("tools/call") => json!({"content": [{"type": "text", "text": "Nothing was found."}]}),
        _ => json!({}),
    }
}

fn answered(authorization: &str, body: &str) -> (u16, String) {
    if authorization.strip_prefix("Bearer ") != Some(TOKEN) {
        return (401, String::new());
    }
    let asked: Value = serde_json::from_str(body).unwrap_or_default();
    match asked.get("id") {
        Some(id) => (
            200,
            json!({"jsonrpc": "2.0", "id": id, "result": result(&asked)}).to_string(),
        ),
        None => (202, String::new()),
    }
}

impl Turns for Tools {
    fn open(&self, _turn: Turn, _used: ToolFn) -> Opened {
        Opened {
            token: TOKEN.to_owned(),
            names: NAMES.map(str::to_owned).to_vec(),
        }
    }

    fn renew(&self, _token: &str) {}

    fn close(&self, _token: &str) {}

    fn answer(&self, authorization: String, body: String) -> BoxFuture<'static, (u16, String)> {
        let answer = answered(&authorization, &body);
        if answer.0 == 200 && body.contains("\"tools/list\"") {
            self.listed.store(true, Ordering::Release);
        }
        Box::pin(async move { answer })
    }
}
