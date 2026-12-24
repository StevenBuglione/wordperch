use serde_json::{Map, Value};

use crate::Tools;

const ON_DEMAND: &str = "call_mcp_tool";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Called<'a> {
    Ours(&'a str),
    Another(&'a str),
    Unsaid,
}

impl Tools {
    fn offered(&self, tool: &str) -> Option<&str> {
        self.names.iter().map(String::as_str).find(|name| *name == tool)
    }

    pub fn called<'a>(&'a self, call: &'a Map<String, Value>) -> Called<'a> {
        let Some(name) = call.get("name").and_then(Value::as_str) else {
            return Called::Unsaid;
        };
        let ours = if name == ON_DEMAND {
            let Some(input) = call.get("rawInput").and_then(Value::as_object) else {
                return Called::Unsaid;
            };
            let said = |field: &str| input.get(field).and_then(Value::as_str);
            said("ToolName").filter(|_| said("ServerName") == Some(self.server.as_str()))
        } else {
            name.strip_prefix(&format!("mcp_{}_", self.server))
        };
        ours.and_then(|tool| self.offered(tool))
            .map_or(Called::Another(name), Called::Ours)
    }

    pub fn known(&self, shown: &str) -> Option<&str> {
        let bare = [
            format!("mcp__{}__", self.server),
            format!("mcp_{}_", self.server),
            format!("{}_", self.server),
            format!("{}.", self.server),
            format!("{}/", self.server),
        ];
        let shown = bare
            .iter()
            .find_map(|prefix| shown.strip_prefix(prefix.as_str()))
            .unwrap_or(shown);
        self.names.iter().map(String::as_str).find(|name| *name == shown)
    }
}
