use serde_json::json;

use crate::json::{Json, Parsed, quote};
use crate::tools::{self, Tool};

pub const VERSIONS: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];
pub const REALM: &str = "Bearer realm=\"WordPerch agents\"";
pub const MAX_BODY: usize = 64 * 1024;

const PARSE_ERROR: i32 = -32_700;
const INVALID_REQUEST: i32 = -32_600;
const METHOD_NOT_FOUND: i32 = -32_601;
const INVALID_PARAMS: i32 = -32_602;

pub const SERVER_VERSION: &str = include_str!("../../../VERSION");

pub const POST_ONLY: &str = r#"{"error":"WordPerch's MCP server answers POST only."}"#;
pub const CROSS_SITE: &str = r#"{"error":"Cross-site requests aren't accepted."}"#;
pub const UNAUTHORIZED: &str = r#"{"error":"Use an agent token from WordPerch's Settings as a Bearer token."}"#;
pub const AI_OFF: &str =
    r#"{"error":"permission_denied","message":"The server's owner has turned AI off for this reader."}"#;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub body: Option<String>,
}

impl Reply {
    const fn new(status: u16, body: String) -> Self {
        Self {
            status,
            body: Some(body),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Caller {
    Agent { allow_changes: bool },
    Turn,
}

#[derive(Debug)]
pub struct Call {
    pub id: Result<String, String>,
    pub tool: Tool,
    pub arguments: Vec<(String, Json)>,
}

#[derive(Debug)]
pub enum Outcome {
    Reply(Reply),
    Call(Call),
}

pub fn same_site(origin: &str, host: Option<&str>) -> bool {
    let host = host.map(|h| h.split(':').next().unwrap_or_default().to_lowercase());
    crate::origin::host(origin).map(|h| h.to_lowercase()) == host
}

pub fn failure(id: Option<&str>, code: i32, message: &str) -> String {
    format!(
        r#"{{"jsonrpc":"2.0","id":{},"error":{{"code":{code},"message":{}}}}}"#,
        id.unwrap_or("null"),
        quote(message)
    )
}

pub fn answer(id: &str, result: &str) -> String {
    format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{result}}}"#)
}

pub fn answered(call: &Call, result: &str) -> Reply {
    match &call.id {
        Ok(id) => Reply::new(200, answer(id, result)),
        Err(message) => Reply::new(500, message.clone()),
    }
}

pub fn result(structured: &str) -> String {
    format!(
        r#"{{"content":[{{"type":"text","text":{}}}],"structuredContent":{structured},"isError":false}}"#,
        quote(structured)
    )
}

pub fn tool_error(text: &str, reason: Option<&str>) -> String {
    let structured = reason.map_or_else(String::new, |r| {
        format!(r#","structuredContent":{}"#, json!({ "error": r, "message": text }))
    });
    format!(
        r#"{{"content":[{{"type":"text","text":{}}}]{structured},"isError":true}}"#,
        quote(text)
    )
}

pub fn refused(reason: &str) -> String {
    tool_error(&tools::explain(reason), Some(reason))
}

pub fn library_unavailable() -> String {
    tool_error(
        "The library isn't reachable right now. Try again in a moment.",
        Some("library_unavailable"),
    )
}

pub fn handle(version: Option<&str>, too_large: bool, body: &Parsed, caller: Caller) -> Outcome {
    if let Some(version) = version.filter(|v| !VERSIONS.contains(v)) {
        let message = format!("Unsupported MCP protocol version {version}.");
        return Outcome::Reply(Reply::new(400, failure(None, INVALID_REQUEST, &message)));
    }
    if too_large {
        return Outcome::Reply(Reply::new(
            413,
            failure(None, INVALID_REQUEST, "The request is too large."),
        ));
    }
    let message = match body {
        Parsed::Value(message) => message,
        Parsed::NotJson | Parsed::Unsure => {
            return Outcome::Reply(Reply::new(400, failure(None, PARSE_ERROR, "The body isn't JSON.")));
        }
    };
    if matches!(message, Json::Array(_)) {
        return Outcome::Reply(Reply::new(
            400,
            failure(None, INVALID_REQUEST, "Batches aren't supported."),
        ));
    }
    let id = message.get("id").filter(|i| i.is_value_primitive()).map(Json::to_json);
    let method = message.get("method").and_then(Json::content);
    let rpc = message.get("jsonrpc").and_then(Json::content);
    if !matches!(message, Json::Object(_)) || rpc != Some("2.0") || (method.is_none() && id.is_none()) {
        return Outcome::Reply(match id.transpose() {
            Ok(id) => Reply::new(
                400,
                failure(id.as_deref(), INVALID_REQUEST, "Not a JSON-RPC 2.0 message."),
            ),
            Err(message) => Reply::new(500, message),
        });
    }
    let (Some(id), Some(method)) = (id, method) else {
        return Outcome::Reply(Reply {
            status: 202,
            body: None,
        });
    };
    let empty = Json::Object(Vec::new());
    let params = message
        .get("params")
        .filter(|p| matches!(p, Json::Object(_)))
        .unwrap_or(&empty);
    match (dispatch(caller, method, params), id) {
        (Ok(Dispatch::Call(tool, arguments)), id) => Outcome::Call(Call { id, tool, arguments }),
        (_, Err(message)) => Outcome::Reply(Reply::new(500, message)),
        (Ok(Dispatch::Result(result)), Ok(id)) => Outcome::Reply(Reply::new(200, answer(&id, &result))),
        (Err((code, message)), Ok(id)) => Outcome::Reply(Reply::new(200, failure(Some(&id), code, &message))),
    }
}

enum Dispatch {
    Result(String),
    Call(Tool, Vec<(String, Json)>),
}

fn dispatch(caller: Caller, method: &str, params: &Json) -> Result<Dispatch, (i32, String)> {
    match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(Json::content);
            let version = asked.filter(|v| VERSIONS.contains(v)).unwrap_or(VERSIONS[0]);
            let instructions = match caller {
                Caller::Agent { .. } => tools::INSTRUCTIONS,
                Caller::Turn => tools::TURN_INSTRUCTIONS,
            };
            let result = json!({
                "protocolVersion": version,
                "capabilities": { "tools": { "listChanged": false } },
                "serverInfo": { "name": "wordperch", "title": "WordPerch", "version": SERVER_VERSION.trim() },
                "instructions": instructions,
            });
            Ok(Dispatch::Result(result.to_string()))
        }
        "ping" => Ok(Dispatch::Result("{}".into())),
        "tools/list" => Ok(Dispatch::Result(tools::tool_list(&offered(caller)).to_string())),
        "tools/call" => {
            let name = params
                .get("name")
                .and_then(Json::content)
                .ok_or_else(|| (INVALID_PARAMS, "A tool call needs a name.".to_owned()))?;
            let tool = offered(caller)
                .into_iter()
                .find(|t| t.name == name)
                .ok_or_else(|| (INVALID_PARAMS, format!("Unknown tool: {name}")))?;
            let arguments = match params.get("arguments") {
                Some(Json::Object(members)) => members.clone(),
                _ => Vec::new(),
            };
            Ok(Dispatch::Call(tool, arguments))
        }
        _ => Err((METHOD_NOT_FOUND, format!("Method not found: {method}"))),
    }
}

fn offered(caller: Caller) -> Vec<Tool> {
    match caller {
        Caller::Agent { allow_changes } => tools::agent_tools(allow_changes),
        Caller::Turn => tools::turn_tools(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bad {
    Arguments(String),
}

#[derive(Debug)]
pub struct Arguments<'a> {
    values: &'a [(String, Json)],
}

impl<'a> Arguments<'a> {
    pub fn new(values: &'a [(String, Json)], tool: &Tool) -> Result<Self, Bad> {
        let allowed = tool.properties();
        if let Some((name, _)) = values.iter().find(|(k, _)| !allowed.contains(&k.as_str())) {
            return Err(Bad::Arguments(format!("Unknown argument: {name}")));
        }
        Ok(Self { values })
    }

    fn get(&self, name: &str) -> Option<&'a Json> {
        self.values
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v)
            .filter(|v| !matches!(v, Json::Null))
    }

    pub fn string(&self, name: &str, max: usize) -> Result<Option<String>, Bad> {
        let Some(value) = self.get(name) else {
            return Ok(None);
        };
        let Json::String(text) = value else {
            return Err(Bad::Arguments(format!("{name} must be a string.")));
        };
        if wordperch_domain::utf16::utf16_len(text) > max {
            return Err(Bad::Arguments(format!("{name} is longer than {max} characters.")));
        }
        Ok(Some(text.clone()))
    }

    pub fn required(&self, name: &str, max: usize) -> Result<String, Bad> {
        self.string(name, max)?
            .filter(|t| !wordperch_domain::utf16::is_blank(t))
            .ok_or_else(|| Bad::Arguments(format!("{name} is required.")))
    }

    pub fn int(&self, name: &str, min: i32, max: i32) -> Result<Option<i32>, Bad> {
        let Some(value) = self.get(name) else {
            return Ok(None);
        };
        let whole = || Bad::Arguments(format!("{name} must be a whole number."));
        let number = match value {
            Json::Literal(raw) => wordperch_domain::json::int_or_null(raw).ok_or_else(whole)?,
            _ => return Err(whole()),
        };
        if !(min..=max).contains(&number) {
            return Err(Bad::Arguments(format!("{name} must be from {min} to {max}.")));
        }
        Ok(Some(number))
    }

    pub fn flag(&self, name: &str) -> Result<Option<bool>, Bad> {
        match self.get(name) {
            None => Ok(None),
            Some(Json::Literal(raw)) => wordperch_domain::json::boolean_or_null(raw)
                .map(Some)
                .ok_or_else(|| Bad::Arguments(format!("{name} must be true or false."))),
            Some(_) => Err(Bad::Arguments(format!("{name} must be true or false."))),
        }
    }

    pub fn raw(&self, name: &str) -> Option<&'a Json> {
        self.values.iter().find(|(k, _)| k == name).map(|(_, v)| v)
    }
}
