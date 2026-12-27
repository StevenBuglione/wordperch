mod service;

use serde_json::json;

use crate::json::{Json, Parsed, quote};
use crate::tools::{self, Tool};
pub use wordperch_mcp_api::rpc::{
    AI_OFF, Arguments, Bad, CROSS_SITE, Call, Caller, MAX_BODY, Outcome, POST_ONLY, REALM, Reply, SERVER_VERSION,
    UNAUTHORIZED,
};

pub const VERSIONS: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];
const TURN_VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const PARSE_ERROR: i32 = -32_700;
const INVALID_REQUEST: i32 = -32_600;
const METHOD_NOT_FOUND: i32 = -32_601;
const INVALID_PARAMS: i32 = -32_602;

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

pub fn handle(version: Option<&str>, too_large: bool, body: &Parsed, caller: Caller<'_>) -> Outcome {
    if let Some(version) = version.filter(|v| !versions(caller).contains(v)) {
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

fn dispatch(caller: Caller<'_>, method: &str, params: &Json) -> Result<Dispatch, (i32, String)> {
    match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(Json::content);
            let version = asked.filter(|v| versions(caller).contains(v)).unwrap_or(VERSIONS[0]);
            let instructions = match caller {
                Caller::Agent { .. } => tools::INSTRUCTIONS.to_owned(),
                Caller::Turn { offers, .. } if offers.book => {
                    let more = [
                        (offers.chats, tools::CHATS_INSTRUCTIONS),
                        (offers.acts, tools::ACTS_INSTRUCTIONS),
                        (offers.pages, tools::PAGES_INSTRUCTIONS),
                        (offers.helpers, tools::HELPERS_INSTRUCTIONS),
                    ];
                    let more = more.into_iter().filter_map(|(on, words)| on.then_some(words));
                    std::iter::once(tools::TURN_INSTRUCTIONS).chain(more).collect()
                }
                Caller::Turn { offers, .. } => {
                    let pages = if offers.pages { tools::PAGES_INSTRUCTIONS } else { "" };
                    let helpers = if offers.helpers {
                        tools::HELPERS_INSTRUCTIONS
                    } else {
                        ""
                    };
                    let about = if offers.project {
                        tools::PROJECT_INSTRUCTIONS
                    } else {
                        tools::OPEN_TURN_INSTRUCTIONS
                    };
                    format!("{about}{pages}{helpers}")
                }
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
            let tool = callable(caller)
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

fn offered(caller: Caller<'_>) -> Vec<Tool> {
    match caller {
        Caller::Agent { allow_changes } => tools::agent_tools(allow_changes),
        Caller::Turn { offers, live } => tools::turn_tools(offers)
            .into_iter()
            .chain(live.iter().cloned())
            .collect(),
    }
}

fn callable(caller: Caller<'_>) -> Vec<Tool> {
    match caller {
        Caller::Agent { .. } => offered(caller),
        Caller::Turn { offers, live } => tools::callable_tools(offers)
            .into_iter()
            .chain(live.iter().cloned())
            .collect(),
    }
}

const fn versions(caller: Caller<'_>) -> &'static [&'static str] {
    match caller {
        Caller::Agent { .. } => &VERSIONS,
        Caller::Turn { .. } => &TURN_VERSIONS,
    }
}
