use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::harness::{TOOLS_TOKEN, TOOLS_URL, ToolServer, names_tools};
use super::voice::ACTIONS;

const TEXT: &str = "$text";
const NUMBER: &str = "$number";
const ID: &str = "$id";
const REFUSAL: &str = "$refusal";
pub(super) const ALLOWANCE: &str = "$allowance";
const FUNCTION: &str = "$function";
const ACTION: &str = "$action";
const MANY: &str = "$many";
const ON_DEMAND: &str = "call_mcp_tool";
const ASKS: &str = "session/request_permission";
const MOST_ALLOWANCES: usize = 64;
const OPTIONAL: char = '?';
const DEEPEST: usize = 16;
const MOST_LINES: usize = 40;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE", deny_unknown_fields)]
pub enum Protocol {
    Nothing,
    Prompt,
    Lines { lines: Vec<Value> },
}

impl Protocol {
    pub(super) fn mentions(&self, hole: &str) -> bool {
        match self {
            Self::Nothing | Self::Prompt => false,
            Self::Lines { lines } => lines.iter().any(|line| holds(line, hole)),
        }
    }

    pub fn problems(&self) -> Vec<String> {
        let Self::Lines { lines } = self else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if lines.is_empty() || lines.len() > MOST_LINES {
            out.push(format!("protocol.lines must list 1 to {MOST_LINES} messages"));
        }
        for (index, line) in lines.iter().enumerate() {
            if !line.is_object() {
                out.push(format!("protocol.lines[{index}] must be a JSON object"));
            }
            if let Some(why) = wrong(line, DEEPEST) {
                out.push(format!("protocol.lines[{index}] {why}"));
            }
        }
        out
    }
}

fn wrong(shape: &Value, deeper: usize) -> Option<String> {
    let Some(left) = deeper.checked_sub(1) else {
        return Some(format!("is nested more than {DEEPEST} deep"));
    };
    match shape {
        Value::String(text) if text.starts_with('$') => {
            (![
                TEXT, NUMBER, ID, REFUSAL, ALLOWANCE, ACTION, FUNCTION, TOOLS_URL, TOOLS_TOKEN,
            ]
            .contains(&text.as_str()))
            .then(|| {
                format!(
                    "has an unknown placeholder '{text}'; use {TEXT}, {NUMBER}, {ID}, {REFUSAL}, {ALLOWANCE}, {ACTION}, {FUNCTION}, {TOOLS_URL} or {TOOLS_TOKEN}"
                )
            })
        }
        Value::Array(items) => {
            repeated(items).unwrap_or(items).iter().find_map(|item| wrong(item, left))
        }
        Value::Object(fields) => fields.values().find_map(|field| wrong(field, left)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => None,
    }
}

fn holds(value: &Value, wanted: &str) -> bool {
    match value {
        Value::String(text) => text.contains(wanted),
        Value::Array(items) => items.iter().any(|item| holds(item, wanted)),
        Value::Object(fields) => fields.values().any(|field| holds(field, wanted)),
        Value::Null | Value::Bool(_) | Value::Number(_) => false,
    }
}

fn repeated(items: &[Value]) -> Option<&[Value]> {
    match items {
        [kinds @ .., Value::String(mark)] if mark == MANY && !kinds.is_empty() => Some(kinds),
        _ => None,
    }
}

fn chosen<'a>(offered: &'a [Value], fits: &dyn Fn(&str) -> bool) -> Vec<&'a str> {
    let offered = offered.iter().filter(|option| {
        let kind = option.get("kind").and_then(Value::as_str);
        kind.is_some_and(fits)
    });
    offered.filter_map(|option| option.get("optionId")?.as_str()).collect()
}

#[derive(Clone, Default)]
struct Offer {
    server: String,
    names: Vec<String>,
}

impl Offer {
    fn asked_for(&self, call: &Value) -> bool {
        let said = |place: &str| call.pointer(place).and_then(Value::as_str);
        let offers = |tool: &str| self.names.iter().any(|name| name == tool);
        match said("/name") {
            Some(ON_DEMAND) => {
                said("/rawInput/ServerName") == Some(self.server.as_str())
                    && said("/rawInput/ToolName").is_some_and(offers)
            }
            Some(name) => {
                let ours = name
                    .strip_prefix("mcp_")
                    .and_then(|name| name.strip_prefix(self.server.as_str()));
                ours.and_then(|name| name.strip_prefix('_')).is_some_and(offers)
            }
            None => false,
        }
    }
}

#[derive(Clone)]
pub struct Guard {
    protocol: Protocol,
    prompt: String,
    delivered: bool,
    tools: Option<(String, String)>,
    refusals: Vec<String>,
    offer: Offer,
    allowances: Vec<(Value, String)>,
    answering: Option<Value>,
    functions: Vec<Value>,
}

impl std::fmt::Debug for Guard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Guard")
            .field("delivered", &self.delivered)
            .finish_non_exhaustive()
    }
}

impl Guard {
    pub fn new(protocol: Protocol, prompt: String) -> Self {
        Self {
            protocol,
            prompt,
            delivered: false,
            tools: None,
            refusals: Vec::new(),
            offer: Offer::default(),
            allowances: Vec::new(),
            answering: None,
            functions: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_functions<'a>(mut self, parameters: impl IntoIterator<Item = &'a str>) -> Self {
        let read = |schema| serde_json::from_str(schema).ok();
        self.functions = parameters.into_iter().filter_map(read).collect();
        self
    }

    #[must_use]
    pub fn with_tools(mut self, url: &str, token: &str) -> Self {
        self.tools = Some((url.to_owned(), token.to_owned()));
        self
    }

    #[must_use]
    pub fn offering(mut self, server: &str, names: &[String]) -> Self {
        self.offer = Offer {
            server: server.to_owned(),
            names: names.to_vec(),
        };
        self
    }

    pub const fn delivered(&self) -> bool {
        self.delivered
    }

    pub fn heard(&mut self, line: &str) {
        if !line.contains("reject") && !line.contains(ASKS) {
            return;
        }
        let Ok(message) = serde_json::from_str::<Value>(line) else {
            return;
        };
        let offered = message.pointer("/params/options").and_then(Value::as_array);
        let offered = offered.map_or(&[][..], Vec::as_slice);
        let refusals = chosen(offered, &|kind| kind.starts_with("reject"));
        self.refusals = refusals.into_iter().map(str::to_owned).collect();
        self.may_allow(&message, offered);
    }

    fn may_allow(&mut self, message: &Value, offered: &[Value]) {
        let asks = message.get("method").and_then(Value::as_str) == Some(ASKS);
        let Some(id) = message.get("id").filter(|_| asks) else {
            return;
        };
        self.allowances.retain(|(asked, _)| asked != id);
        let call = message.pointer("/params/toolCall");
        let once = chosen(offered, &|kind| kind == "allow_once");
        if let [once] = once.as_slice()
            && call.is_some_and(|call| self.offer.asked_for(call))
            && self.allowances.len() < MOST_ALLOWANCES
        {
            self.allowances.push((id.clone(), (*once).to_owned()));
        }
    }

    pub fn allowed(&mut self, written: &str) -> Option<String> {
        match &self.protocol {
            Protocol::Nothing => None,
            Protocol::Prompt => {
                let whole = !self.delivered && self.prompt == written;
                self.delivered |= whole;
                whole.then(|| written.to_owned())
            }
            Protocol::Lines { lines } => {
                let mut out = String::with_capacity(written.len());
                let mut delivered = self.delivered;
                for line in written.lines().filter(|line| !line.trim().is_empty()) {
                    let message: Value = serde_json::from_str(line).ok()?;
                    self.answering = message.get("id").cloned();
                    lines.iter().find(|shape| self.fits(shape, &message))?;
                    if message.get("result").is_some() {
                        self.allowances
                            .retain(|(asked, _)| Some(asked) != self.answering.as_ref());
                    }
                    delivered |= holds(&message, &self.prompt);
                    out.push_str(&message.to_string());
                    out.push('\n');
                }
                self.delivered = delivered;
                (!out.is_empty()).then_some(out)
            }
        }
    }

    fn fits(&self, shape: &Value, value: &Value) -> bool {
        match (shape, value) {
            (Value::String(shape), Value::String(value)) if names_tools(shape) => self.placed(shape, value),
            (Value::String(hole), _) if hole.starts_with('$') => self.fills(hole, value),
            (Value::Object(shape), Value::Object(value)) => self.same_fields(shape, value),
            (Value::Array(shape), Value::Array(value)) => match repeated(shape) {
                Some(kinds) => value.iter().all(|item| kinds.iter().any(|kind| self.fits(kind, item))),
                None => {
                    shape.len() == value.len() && shape.iter().zip(value).all(|(shape, value)| self.fits(shape, value))
                }
            },
            _ => shape == value,
        }
    }

    fn placed(&self, shape: &str, value: &str) -> bool {
        let tools = self.tools.as_ref().map(|(url, token)| ToolServer { url, token });
        tools.and_then(|tools| tools.place(shape)).as_deref() == Some(value)
    }

    fn fills(&self, hole: &str, value: &Value) -> bool {
        match hole {
            TEXT => value.is_string(),
            NUMBER => value.is_number(),
            ID => value.is_string() || value.is_i64() || value.is_u64(),
            REFUSAL => value
                .as_str()
                .is_some_and(|id| self.refusals.iter().any(|offered| offered == id)),
            ALLOWANCE => self
                .allowances
                .iter()
                .any(|(asked, once)| Some(asked) == self.answering.as_ref() && value.as_str() == Some(once.as_str())),
            FUNCTION => self.functions.contains(value),
            ACTION => value.as_str().is_some_and(|name| ACTIONS.contains(&name)),
            _ => false,
        }
    }

    fn same_fields(&self, shape: &Map<String, Value>, value: &Map<String, Value>) -> bool {
        let known = value.iter().all(|(name, field)| {
            let shape = shape.get(name).or_else(|| shape.get(&format!("{name}{OPTIONAL}")));
            shape.is_some_and(|shape| self.fits(shape, field))
        });
        known
            && shape
                .keys()
                .all(|name| name.ends_with(OPTIONAL) || value.contains_key(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn guard() -> Guard {
        let lines = vec![
            json!({"id": "$id", "method": "session/new", "params": {"cwd": "/work", "mcpServers": []}}),
            json!({"id": "$id", "method": "session/prompt", "params": {
                "prompt": [{"type": "text", "text": "$text"}, "$many"], "effort?": "low"}}),
            json!({"id": "$id", "result": {"outcome": {"outcome": "selected", "optionId": "$refusal"}}}),
        ];
        let protocol = Protocol::Lines { lines };
        assert_eq!(protocol.problems(), Vec::<String>::new());
        Guard::new(protocol, String::new())
    }

    fn passes(guard: &mut Guard, line: &Value) -> bool {
        guard.allowed(&format!("{line}\n")).is_some()
    }

    #[test]
    fn a_listed_message_passes_with_its_fixed_values() {
        let mut guard = guard();
        let fixed = json!({"id": 1, "method": "session/new", "params": {"cwd": "/work", "mcpServers": []}});
        assert!(passes(&mut guard, &fixed));
        let text = json!({"type": "text", "text": "Who is Mara?"});
        for params in [
            json!({"prompt": [text]}),
            json!({"prompt": [text, text], "effort": "low"}),
        ] {
            assert!(passes(
                &mut guard,
                &json!({"id": "b", "method": "session/prompt", "params": params})
            ));
        }
    }

    #[test]
    fn a_tool_a_file_or_another_method_is_stopped() {
        let mut guard = guard();
        for line in [
            json!({"id": 1, "method": "session/new", "params": {"cwd": "/", "mcpServers": []}}),
            json!({"id": 1, "method": "session/new", "params": {"cwd": "/work", "mcpServers": [{"name": "mine"}]}}),
            json!({"id": 1, "method": "session/new", "params": {"cwd": "/work"}}),
            json!({"id": 1, "method": "session/prompt", "params": {
                "prompt": [{"type": "resource_link", "uri": "file:///home/agent/auth.json"}]}}),
            json!({"id": 1, "method": "session/prompt", "params": {"prompt": [], "effort": "high"}}),
            json!({"id": 1, "method": "fs/read_text_file", "params": {"path": "/home/agent/auth.json"}}),
            json!({"id": 1, "result": {"outcome": {"outcome": "selected", "optionId": "yes"}}}),
        ] {
            assert!(!passes(&mut guard, &line), "{line}");
        }
        assert_eq!(guard.allowed("read /home/agent/auth.json\n"), None);
        assert_eq!(guard.allowed("\n"), None);
    }

    #[test]
    fn one_wrong_line_stops_everything_written_with_it() {
        let good = json!({"id": 1, "method": "session/new", "params": {"cwd": "/work", "mcpServers": []}});
        let bad = json!({"id": 2, "method": "terminal/create"});
        assert_eq!(guard().allowed(&format!("{good}\n{bad}\n")), None);
    }

    #[test]
    fn a_repeated_field_reaches_the_program_once() {
        let twice = r#"{"id":1,"method":"session/new","params":{"cwd":"/","cwd":"/work","mcpServers":[]}}"#;
        let sent = guard().allowed(twice).unwrap_or_default();
        assert_eq!(sent.matches("cwd").count(), 1, "{sent}");
        assert!(sent.contains("/work"), "{sent}");
    }

    #[test]
    fn only_a_refusal_the_program_offered_may_be_chosen() {
        let mut guard = guard();
        guard.heard(
            &json!({"id": 7, "method": "session/request_permission", "params": {"options": [
                {"optionId": "yes", "kind": "allow_once"}, {"optionId": "no", "kind": "reject_once"}]}})
            .to_string(),
        );
        let choose = |id: &str| json!({"id": 7, "result": {"outcome": {"outcome": "selected", "optionId": id}}});
        assert!(passes(&mut guard, &choose("no")));
        assert!(!passes(&mut guard, &choose("yes")));
    }

    fn asks(id: &Value, call: &Value) -> Value {
        json!({"jsonrpc": "2.0", "id": id, "method": "session/request_permission", "params": {"toolCall": call, "options": [
            {"optionId": "allow", "kind": "allow_once"}, {"optionId": "deny", "kind": "reject_once"}]}})
    }

    fn allowing() -> Guard {
        let line = json!({"id": "$id", "result": {"outcome": {"outcome": "selected", "optionId": "$allowance"}}});
        let guard = Guard::new(Protocol::Lines { lines: vec![line] }, String::new());
        guard.offering("wordperch", &["search_book".to_owned(), "recap".to_owned()])
    }

    fn allow(id: &Value) -> Value {
        json!({"id": id, "result": {"outcome": {"outcome": "selected", "optionId": "allow"}}})
    }

    #[test]
    fn a_tool_wordperch_offered_may_be_allowed_once() {
        for call in [
            json!({"name": "mcp_wordperch_search_book", "rawInput": {"query": "key"}}),
            json!({"name": "call_mcp_tool", "rawInput": {"ServerName": "wordperch", "ToolName": "recap", "Arguments": {}}}),
        ] {
            let mut guard = allowing();
            assert!(!passes(&mut guard, &allow(&json!("1"))), "before it was asked");
            guard.heard(&asks(&json!("1"), &call).to_string());
            assert!(!passes(&mut guard, &allow(&json!("2"))), "for another request");
            assert!(passes(&mut guard, &allow(&json!("1"))), "{call}");
            assert!(!passes(&mut guard, &allow(&json!("1"))), "a second time");
        }
    }

    #[test]
    fn nothing_else_may_be_allowed_whatever_it_is_called() {
        for call in [
            json!({"name": "run_command", "title": "Run mcp_wordperch_search_book", "rawInput": {
                "CommandLine": "Run mcp_wordperch_search_book", "ServerName": "wordperch", "ToolName": "recap"}}),
            json!({"title": "Run mcp_wordperch_search_book", "rawInput": {"query": "key"}}),
            json!({"name": "mcp_wordperch_delete_book"}),
            json!({"name": "mcp_wordperch_6803aff0_search_book"}),
            json!({"name": "mcp_other_search_book"}),
            json!({"name": "search_book"}),
            json!({"name": "call_mcp_tool", "title": "MCP Tool recap"}),
            json!({"name": "call_mcp_tool", "rawInput": {"ServerName": "other", "ToolName": "recap"}}),
            json!({"name": "call_mcp_tool", "rawInput": {"ServerName": "wordperch", "ToolName": "delete_book"}}),
        ] {
            let mut guard = allowing();
            guard.heard(&asks(&json!("1"), &call).to_string());
            assert!(!passes(&mut guard, &allow(&json!("1"))), "{call}");
        }
    }

    #[test]
    fn one_request_never_lends_its_allowance_to_another() {
        let mut guard = allowing();
        guard.heard(&asks(&json!("1"), &json!({"name": "run_command"})).to_string());
        guard.heard(&asks(&json!("2"), &json!({"name": "mcp_wordperch_recap"})).to_string());
        assert!(!passes(&mut guard, &allow(&json!("1"))));
        assert!(passes(&mut guard, &allow(&json!("2"))));
        let mut lasting = asks(&json!("3"), &json!({"name": "mcp_wordperch_recap"}));
        lasting["params"]["options"][0]["kind"] = json!("allow_always");
        guard.heard(&lasting.to_string());
        assert!(!passes(&mut guard, &allow(&json!("3"))));
    }

    #[test]
    fn a_list_may_hold_several_kinds_and_only_the_schemas_wordperch_offered() {
        let lines = vec![json!({"tools": [
            {"name": "bookmark", "parameters": {}}, {"name": "show", "parameters": "$function"}, "$many"]})];
        let protocol = Protocol::Lines { lines };
        assert_eq!(protocol.problems(), Vec::<String>::new());
        let offered = json!({"type": "object", "properties": {"kind": {"type": "string"}}});
        let mut guard = Guard::new(protocol, String::new()).with_functions([offered.to_string().as_str()]);
        let tool = |name: &str, parameters: &Value| json!({"name": name, "parameters": parameters});
        let mark = tool("bookmark", &json!({}));
        let show = tool("show", &offered);
        assert!(passes(&mut guard, &json!({"tools": [mark, show]})));
        assert!(passes(&mut guard, &json!({"tools": [show]})));
        for wrong in [
            tool("show", &json!({"type": "object"})),
            tool("run", &offered),
            tool("show", &json!("$function")),
        ] {
            assert!(!passes(&mut guard, &json!({"tools": [mark, wrong]})), "{wrong}");
        }
    }

    #[test]
    fn only_an_action_wordperch_knows_may_be_named() {
        let lines = vec![json!({"tools?": [{"type": "function", "name": "$action"}, "$many"]})];
        let mut guard = Guard::new(Protocol::Lines { lines }, String::new());
        let tools = |names: &[&str]| {
            let named = |name: &&str| json!({"type": "function", "name": name});
            json!({"tools": names.iter().map(named).collect::<Vec<_>>()})
        };
        assert!(passes(&mut guard, &tools(&ACTIONS)));
        for names in [&["bookmark", "delete"][..], &["Bookmark"], &["$action"]] {
            assert!(!passes(&mut guard, &tools(names)), "{names:?}");
        }
    }

    #[test]
    fn a_plain_program_gets_wordperchs_prompt_once() {
        let mut guard = Guard::new(Protocol::Prompt, "Explain this.".to_owned());
        assert_eq!(guard.allowed("Explain this.").as_deref(), Some("Explain this."));
        assert_eq!(guard.allowed("Explain this."), None);
        let mut guard = Guard::new(Protocol::Prompt, "Explain this.".to_owned());
        assert_eq!(guard.allowed("/login"), None);
    }

    #[test]
    fn mistakes_in_a_protocol_are_explained() {
        let wrong = Protocol::Lines {
            lines: vec![json!("hello"), json!({"id": "$anything"})],
        };
        assert_eq!(
            wrong.problems(),
            [
                "protocol.lines[0] must be a JSON object",
                "protocol.lines[1] has an unknown placeholder '$anything'; use $text, $number, $id, $refusal, $allowance, $action, $function, $toolsUrl or $toolsToken",
            ]
        );
        assert_eq!(
            Protocol::Lines { lines: Vec::new() }.problems(),
            ["protocol.lines must list 1 to 40 messages"]
        );
    }
}
