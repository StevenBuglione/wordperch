//! Kotlin's recorded `/mcp` exchanges (`tests/fixtures/intelligence/mcp.json`, from `McpVectorsTest`) through the
//! protocol layer: the tool lists byte for byte, every reply's status and body, and the explanations.

#![allow(clippy::expect_used)]

use std::path::PathBuf;

use base64::Engine as _;
use serde_json::Value;
use wordperch_mcp::json::{Parsed, parse};
use wordperch_mcp::rpc::{self, Caller, Outcome, Reply};
use wordperch_mcp::tools;

fn vectors() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/intelligence/mcp.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("the vectors")).expect("JSON vectors")
}

#[test]
fn tool_lists_match_kotlin() {
    let v = vectors();
    let lists = &v["lists"];
    let reader = tools::tool_list(&tools::agent_tools(false));
    let changes = tools::tool_list(&tools::agent_tools(true));
    let turn = tools::tool_list(&tools::turn_tools());
    // Key order counts: the lists are compared as written.
    assert_eq!(reader.to_string(), lists["reader"].to_string());
    assert_eq!(changes.to_string(), lists["allowChanges"].to_string());
    assert_eq!(turn.to_string(), lists["turn"].to_string());
    assert_eq!(lists["instructions"], tools::INSTRUCTIONS);
    assert_eq!(lists["turnInstructions"], tools::TURN_INSTRUCTIONS);
    assert_eq!(lists["versions"], serde_json::json!(rpc::VERSIONS));
    for (reason, text) in lists["explain"].as_object().expect("explanations") {
        assert_eq!(tools::explain(reason), text.as_str().expect("text"), "{reason}");
    }
}

/// A recorded request's body.
fn body(request: &Value) -> Vec<u8> {
    if let Some(text) = request["body"].as_str() {
        return text.as_bytes().to_vec();
    }
    if let Some(encoded) = request["bodyBase64"].as_str() {
        return base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .expect("base64");
    }
    let pattern = request["bodyPattern"].as_str().expect("a body");
    if pattern.contains("<65536 x>") {
        return pattern.replace("<65536 x>", &"x".repeat(65_536)).into_bytes();
    }
    let short = pattern.replace("<x to 65536 bytes>", "");
    pattern
        .replace("<x to 65536 bytes>", &"x".repeat(65_536 - short.len()))
        .into_bytes()
}

fn header<'a>(request: &'a Value, name: &str) -> Option<&'a str> {
    request["headers"]
        .as_array()?
        .iter()
        .find(|h| h[0].as_str().is_some_and(|n| n.eq_ignore_ascii_case(name)))
        .and_then(|h| h[1].as_str())
}

/// The reply Rust gives, with the token checks of the HTTP crate stood in by the vectors' placeholders.
fn served(name: &str, request: &Value) -> (u16, String) {
    if request["method"] != "POST" {
        return (405, rpc::POST_ONLY.into());
    }
    if let Some(origin) = header(request, "Origin")
        && !rpc::same_site(origin, header(request, "Host")).expect("an Origin Rust reads")
    {
        return (403, rpc::CROSS_SITE.into());
    }
    let caller = match header(request, "Authorization") {
        Some("Bearer <reader token>") if name == "AI turned off for the reader" => {
            return (403, rpc::AI_OFF.into());
        }
        Some("Bearer <reader token>") => Caller::Agent { allow_changes: false },
        Some("Bearer <changes token>") => Caller::Agent { allow_changes: true },
        Some("Bearer <turn token>") => Caller::Turn,
        _ => return (401, rpc::UNAUTHORIZED.into()),
    };
    let bytes = body(request);
    let too_large = bytes.len() > rpc::MAX_BODY;
    let parsed = if too_large { Parsed::NotJson } else { parse(&bytes) };
    assert_ne!(parsed, Parsed::Unsure, "{name}: Rust answers it");
    match rpc::handle(header(request, "MCP-Protocol-Version"), too_large, &parsed, caller) {
        Outcome::Reply(Reply { status, body }) => (status, body.unwrap_or_default()),
        Outcome::Call(call) => panic!("{name}: a tool call, {}", call.tool.name),
    }
}

#[test]
fn replies_match_kotlin() {
    let v = vectors();
    let cases = v["served"].as_array().expect("cases");
    assert!(cases.len() >= 90);
    let version = format!(r#""version":"{}""#, rpc::SERVER_VERSION.trim());
    for case in cases {
        let name = case["name"].as_str().expect("a name");
        let (status, body) = served(name, &case["request"]);
        assert_eq!(u64::from(status), case["status"], "{name}");
        let body = body.replace(&version, r#""version":"<version>""#);
        assert_eq!(body, case["body"].as_str().expect("a body"), "{name}");
    }
}

#[test]
fn the_tool_list_is_valid_mcp() {
    let list = tools::tool_list(&tools::agent_tools(true));
    let parsed: rmcp::model::ListToolsResult = serde_json::from_value(list).expect("MCP's ListToolsResult");
    assert_eq!(parsed.tools.len(), 10);
}
