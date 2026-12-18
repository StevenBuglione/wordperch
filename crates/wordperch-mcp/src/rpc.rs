//! Kotlin's stateless JSON-RPC over one `POST` (`mcp/Mcp.kt` `handleMcp`, `dispatch`, `dispatchTurn`): the checks in
//! Kotlin's order, the replies word for word, and the tool call a request asks for, which the caller runs.

use serde_json::json;

use crate::json::{Json, Parsed, quote};
use crate::tools::{self, Tool};

/// The protocol versions spoken, newest first. An `initialize` asking for another is answered with the newest.
pub const VERSIONS: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];
/// The `WWW-Authenticate` value of a refusal.
pub const REALM: &str = "Bearer realm=\"WordPerch agents\"";
/// The largest body read, in bytes.
pub const MAX_BODY: usize = 64 * 1024;

const PARSE_ERROR: i32 = -32_700;
const INVALID_REQUEST: i32 = -32_600;
const METHOD_NOT_FOUND: i32 = -32_601;
const INVALID_PARAMS: i32 = -32_602;

/// The server's version, as Kotlin's jar names it (`serverVersion`).
pub const SERVER_VERSION: &str = include_str!("../../../gradle/wordperch-version.txt");

/// The body of `GET` and `DELETE` (405, `Allow: POST`).
pub const POST_ONLY: &str = r#"{"error":"WordPerch's MCP server answers POST only."}"#;
/// The body of a cross-site request (403).
pub const CROSS_SITE: &str = r#"{"error":"Cross-site requests aren't accepted."}"#;
/// The body of a request without a token that opens the library (401, with [`REALM`]).
pub const UNAUTHORIZED: &str = r#"{"error":"Use an agent token from WordPerch's Settings as a Bearer token."}"#;
/// The body for a reader the owner turned AI off for (403).
pub const AI_OFF: &str =
    r#"{"error":"permission_denied","message":"The server's owner has turned AI off for this reader."}"#;

/// A reply: its status and JSON body; `None` for 202, which has none.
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

/// Who the request acts as, once its token opened the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Caller {
    /// A reader's own agent token; the changes are offered when its reader allowed them.
    Agent { allow_changes: bool },
    /// A chat turn's token (#215).
    Turn,
}

/// A tool call the caller runs: the request's `id` as kotlinx writes it (or the message of the exception writing it
/// throws once the tool has run), the tool and its arguments.
#[derive(Debug)]
pub struct Call {
    pub id: Result<String, String>,
    pub tool: Tool,
    pub arguments: Vec<(String, Json)>,
}

/// What a request comes to.
#[derive(Debug)]
pub enum Outcome {
    Reply(Reply),
    Call(Call),
}

/// `Origin`'s host, as `java.net.URI(origin).host` reads it, against `Host`'s before any `:`, both lower-cased:
/// whether the request may go on. `None` when Rust can't be sure how Java reads the `Origin`.
pub fn same_site(origin: &str, host: Option<&str>) -> Option<bool> {
    let host = host.map(|h| h.split(':').next().unwrap_or_default().to_ascii_lowercase());
    // A character `java.net.URI` never accepts makes the parse fail, and without `//` there is no authority: either
    // way the host is null.
    if origin
        .chars()
        .any(|c| c.is_ascii_control() || " \"<>\\^`{|}".contains(c))
        || !origin.contains("//")
    {
        return Some(false);
    }
    // A header Ktor reads as ISO-8859-1: `java.net.URI` refuses a C1 control or a no-break space anywhere, and a
    // host outside ASCII is a registry authority without a host. The host is null either way.
    let authority = origin
        .split_once("//")
        .map_or("", |(_, rest)| rest.split(['/', '?', '#']).next().unwrap_or(""));
    if origin.chars().any(|c| ('\u{80}'..='\u{a0}').contains(&c)) || !authority.is_ascii() {
        return Some(false);
    }
    let (scheme, rest) = origin.split_once("://")?;
    let mut scheme_chars = scheme.chars();
    if !scheme_chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        || !scheme_chars.all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    {
        return None;
    }
    let (name, port) = rest.split_once(':').unwrap_or((rest, ""));
    if !port.bytes().all(|b| b.is_ascii_digit()) || (rest.contains(':') && port.is_empty()) || port.len() > 5 {
        return None;
    }
    let labels: Vec<&str> = name.split('.').collect();
    let label = |l: &str| {
        !l.is_empty()
            && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && !l.starts_with('-')
            && !l.ends_with('-')
    };
    // Java's server-based authority: a host name whose last label starts with a letter. Anything else (an address,
    // a trailing dot, user information, a path) is Kotlin's to read.
    if !labels.iter().all(|l| label(l)) || !labels.last()?.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return None;
    }
    Some(host.as_deref() == Some(name.to_ascii_lowercase().as_str()))
}

/// `failure(id, code, message)`.
pub fn failure(id: Option<&str>, code: i32, message: &str) -> String {
    format!(
        r#"{{"jsonrpc":"2.0","id":{},"error":{{"code":{code},"message":{}}}}}"#,
        id.unwrap_or("null"),
        quote(message)
    )
}

/// A result for the request `id`.
pub fn answer(id: &str, result: &str) -> String {
    format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{result}}}"#)
}

/// The reply to a tool call: its result, or Ktor's 500 with the message of the exception writing the `id` threw.
pub fn answered(call: &Call, result: &str) -> Reply {
    match &call.id {
        Ok(id) => Reply::new(200, answer(id, result)),
        Err(message) => Reply::new(500, message.clone()),
    }
}

/// A tool's result: its JSON as text and as structured content.
pub fn result(structured: &str) -> String {
    format!(
        r#"{{"content":[{{"type":"text","text":{}}}],"structuredContent":{structured},"isError":false}}"#,
        quote(structured)
    )
}

/// A tool's failure, with the reason as structured content when there is one (`toolError`).
pub fn tool_error(text: &str, reason: Option<&str>) -> String {
    let structured = reason.map_or_else(String::new, |r| {
        format!(r#","structuredContent":{}"#, json!({ "error": r, "message": text }))
    });
    format!(
        r#"{{"content":[{{"type":"text","text":{}}}]{structured},"isError":true}}"#,
        quote(text)
    )
}

/// A reader-facing failure as a tool's result: what it means, and the reason.
pub fn refused(reason: &str) -> String {
    tool_error(&tools::explain(reason), Some(reason))
}

/// The library didn't answer (`LibraryFailure`).
pub fn library_unavailable() -> String {
    tool_error(
        "The library isn't reachable right now. Try again in a moment.",
        Some("library_unavailable"),
    )
}

/// Everything after the token check: the protocol version header, the body's size and form, then the method. A
/// `Parsed::Unsure` body (nested too deeply) never reaches here: the HTTP layer leaves it unanswered.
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
        // A notification, or a client's answer to a request: nothing to send back.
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
        // Writing the reply throws: Ktor's 500 with the exception's message.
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

/// A problem with a tool's arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bad {
    /// Answered as a tool error, so the agent can correct the call.
    Arguments(String),
}

/// A tool's arguments, checked as Kotlin's `Arguments` checks them.
#[derive(Debug)]
pub struct Arguments<'a> {
    values: &'a [(String, Json)],
}

impl<'a> Arguments<'a> {
    /// Refuses the first argument the tool doesn't name.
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

    /// A string of at most `max` UTF-16 units, or `None` when it is missing or `null`.
    pub fn string(&self, name: &str, max: usize) -> Result<Option<String>, Bad> {
        let Some(value) = self.get(name) else {
            return Ok(None);
        };
        let Json::String(text) = value else {
            return Err(Bad::Arguments(format!("{name} must be a string.")));
        };
        if wordperch_domain::kotlin::utf16_len(text) > max {
            return Err(Bad::Arguments(format!("{name} is longer than {max} characters.")));
        }
        Ok(Some(text.clone()))
    }

    /// A string that isn't blank.
    pub fn required(&self, name: &str, max: usize) -> Result<String, Bad> {
        self.string(name, max)?
            .filter(|t| !wordperch_domain::kotlin::is_blank(t))
            .ok_or_else(|| Bad::Arguments(format!("{name} is required.")))
    }

    /// A whole number from `min` to `max`.
    pub fn int(&self, name: &str, min: i32, max: i32) -> Result<Option<i32>, Bad> {
        let Some(value) = self.get(name) else {
            return Ok(None);
        };
        let whole = || Bad::Arguments(format!("{name} must be a whole number."));
        let number = match value {
            Json::Literal(raw) => wordperch_domain::kotlinx::int_or_null(raw).ok_or_else(whole)?,
            _ => return Err(whole()),
        };
        if !(min..=max).contains(&number) {
            return Err(Bad::Arguments(format!("{name} must be from {min} to {max}.")));
        }
        Ok(Some(number))
    }

    /// `true` or `false`.
    pub fn flag(&self, name: &str) -> Result<Option<bool>, Bad> {
        match self.get(name) {
            None => Ok(None),
            Some(Json::Literal(raw)) => wordperch_domain::kotlinx::boolean_or_null(raw)
                .map(Some)
                .ok_or_else(|| Bad::Arguments(format!("{name} must be true or false."))),
            Some(_) => Err(Bad::Arguments(format!("{name} must be true or false."))),
        }
    }

    /// An argument as sent, for a card's data.
    pub fn raw(&self, name: &str) -> Option<&'a Json> {
        self.values.iter().find(|(k, _)| k == name).map(|(_, v)| v)
    }
}
