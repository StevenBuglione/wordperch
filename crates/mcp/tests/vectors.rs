#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "a vector that cannot be read, or a request served as a tool call, fails the test"
)]

use std::path::PathBuf;

use base64::Engine as _;
use serde_json::Value;
use wordperch_mcp::json::{Parsed, parse};
use wordperch_mcp::rpc::{self, Caller, Outcome, Reply};
use wordperch_mcp::tools;
use wordperch_mcp_api::tools::Offers;

fn vectors() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/intelligence/mcp.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("the vectors")).expect("JSON vectors")
}

#[test]
fn tool_lists_match_the_vectors() {
    let v = vectors();
    let lists = &v["lists"];
    let reader = tools::tool_list(&tools::agent_tools(false));
    let changes = tools::tool_list(&tools::agent_tools(true));
    let turn = tools::tool_list(&tools::turn_tools(CHATS));
    let open = tools::tool_list(&tools::turn_tools(Offers::default()));
    assert_eq!(reader.to_string(), lists["reader"].to_string());
    assert_eq!(changes.to_string(), lists["allowChanges"].to_string());
    assert_eq!(turn.to_string(), lists["turn"].to_string());
    assert_eq!(open.to_string(), lists["turnWithoutBook"].to_string());
    assert_eq!(lists["instructions"], tools::INSTRUCTIONS);
    assert_eq!(lists["turnInstructions"], tools::TURN_INSTRUCTIONS);
    assert_eq!(lists["turnWithoutBookInstructions"], tools::OPEN_TURN_INSTRUCTIONS);
    assert_eq!(lists["versions"], serde_json::json!(rpc::VERSIONS));
    for (reason, text) in lists["explain"].as_object().expect("explanations") {
        assert_eq!(tools::explain(reason), text.as_str().expect("text"), "{reason}");
    }
}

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

const BOOK: Offers = Offers {
    nothing: false,
    book: true,
    acts: false,
    chats: false,
    passage: false,
    project: false,
    pages: false,
    helpers: false,
};
const PROJECT: Offers = Offers {
    book: false,
    project: true,
    chats: true,
    ..BOOK
};
const CHATS: Offers = Offers { chats: true, ..BOOK };
const ACTS: Offers = Offers { acts: true, ..BOOK };
const ALL: Offers = Offers { acts: true, ..CHATS };

fn header<'a>(request: &'a Value, name: &str) -> Option<&'a str> {
    request["headers"]
        .as_array()?
        .iter()
        .find(|h| h[0].as_str().is_some_and(|n| n.eq_ignore_ascii_case(name)))
        .and_then(|h| h[1].as_str())
}

fn served(name: &str, request: &Value) -> (u16, String) {
    if request["method"] != "POST" {
        return (405, rpc::POST_ONLY.into());
    }
    if let Some(origin) = header(request, "Origin")
        && !rpc::same_site(origin, header(request, "Host"))
    {
        return (403, rpc::CROSS_SITE.into());
    }
    let caller = match header(request, "Authorization") {
        Some("Bearer <reader token>") if name == "AI turned off for the reader" => {
            return (403, rpc::AI_OFF.into());
        }
        Some("Bearer <reader token>") => Caller::Agent { allow_changes: false },
        Some("Bearer <changes token>") => Caller::Agent { allow_changes: true },
        Some("Bearer <turn token>") => Caller::Turn {
            offers: CHATS,
            live: &[],
        },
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
fn replies_match_the_vectors() {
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
    for (offered, count) in [
        (tools::agent_tools(true), 17),
        (tools::turn_tools(BOOK), 8),
        (tools::turn_tools(CHATS), 13),
        (tools::turn_tools(ACTS), 17),
        (tools::turn_tools(ALL), 22),
        (tools::turn_tools(PROJECT), 13),
        (tools::turn_tools(Offers::default()), 2),
        (tools::turn_tools(Offers { book: false, ..ALL }), 2),
        (tools::turn_tools(Offers { nothing: true, ..ALL }), 0),
    ] {
        let list = tools::tool_list(&offered);
        let parsed: rmcp::model::ListToolsResult = serde_json::from_value(list).expect("MCP's ListToolsResult");
        assert_eq!(parsed.tools.len(), count);
    }
}

#[test]
fn a_turns_tools_are_named_and_titled() {
    assert!(!tools::turn_names(ALL).contains(&tools::PASSAGE_TOOL));
    let seen = tools::turn_names(Offers { passage: true, ..ALL });
    assert!(seen.contains(&tools::PASSAGE_TOOL));
    assert_eq!(tools::turn_title(tools::PASSAGE_TOOL), "Read the passage");
    assert_eq!(tools::turn_names(CHATS).len(), 13);
    assert!(
        tools::turn_tools(CHATS)
            .iter()
            .all(|tool| tool.write == ["remember", "forget"].contains(&tool.name))
    );
    assert_eq!(
        tools::turn_names(Offers::default()),
        ["search_library", "read_conversation"]
    );
    assert_eq!(tools::turn_title("search_book"), "Search the book");
    assert_eq!(tools::turn_title("elsewhere"), "Looked it up");
}

#[test]
fn in_a_project_every_look_in_a_book_names_the_book_and_the_chats_are_the_projects() {
    assert_eq!(tools::turn_names(PROJECT), tools::turn_names(CHATS));
    let books = [
        "list_chapters",
        "get_chapter",
        "search_book",
        "xray",
        "recap",
        "list_notes",
    ];
    for tool in tools::turn_tools(PROJECT) {
        let required = tool.schema["required"].as_array().cloned().unwrap_or_default();
        let looks = books.contains(&tool.name);
        assert_eq!(required.contains(&"book_id".into()), looks, "{}", tool.name);
        assert_eq!(tool.properties().contains(&"book_id"), looks, "{}", tool.name);
        assert!(!tool.description.contains("this book"), "{}", tool.description);
        assert!(!tool.title.contains("this book"), "{}", tool.title);
        assert!(!tool.schema.to_string().contains("this turn is about one book"));
    }
}

#[test]
fn antigravitys_voice_loads_every_tool_a_turn_may_offer_up_front() {
    let source = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../plugins/contract-fixtures/wordperch-antigravity.json"
    );
    let plugin: Value = serde_json::from_slice(&std::fs::read(source).unwrap()).unwrap();
    let files = &plugin["harness"]["terminal"]["files"];
    let loaded = &files[".gemini/config/mcp_config.json"]["mcpServers"]["wordperch"]["tools"];
    for name in tools::turn_names(Offers { passage: true, ..ALL }) {
        assert_eq!(loaded[name]["eager"], true, "{name}");
    }
}

#[test]
fn a_turns_tools_fit_what_antigravity_loads_up_front() {
    let list = tools::tool_list(&tools::turn_tools(Offers { passage: true, ..ALL }));
    let listed = list["tools"].as_array().unwrap();
    let size: usize = listed
        .iter()
        .map(|tool| ["name", "description", "inputSchema"].map(|field| tool[field].to_string().len()))
        .map(|sizes| sizes.iter().sum::<usize>())
        .sum();
    assert!(size < 14_000, "{size}");
}

#[test]
fn an_agent_is_offered_actions_only_while_the_reader_can_be_moved() {
    let acts = [
        "pause_reading",
        "continue_reading",
        "go_back",
        "go_forward",
        "go_to_chapter",
        "return_to_place",
        "bookmark_passage",
        "write_note",
        "undo_last",
    ];
    let offered = tools::turn_names(ALL);
    assert_eq!(offered.get(13..), Some(&acts[..]));
    for tool in tools::turn_tools(ALL) {
        let writes = acts.contains(&tool.name) || ["remember", "forget"].contains(&tool.name);
        assert_eq!(tool.write, writes, "{}", tool.name);
        assert_eq!(tool.schema["additionalProperties"], false, "{}", tool.name);
    }
    let call = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"go_back","arguments":{}}}"#;
    let ask = |acts| {
        rpc::handle(
            None,
            false,
            &parse(call.as_bytes()),
            Caller::Turn {
                offers: Offers { acts, ..CHATS },
                live: &[],
            },
        )
    };
    assert!(matches!(ask(true), Outcome::Call(_)));
    assert!(matches!(ask(false), Outcome::Reply(Reply { body: Some(body), .. }) if body.contains("Unknown tool")));
    for allow_changes in [true, false] {
        let agent = rpc::handle(None, false, &parse(call.as_bytes()), Caller::Agent { allow_changes });
        assert!(
            matches!(agent, Outcome::Reply(_)),
            "a token of the reader's own never moves them"
        );
    }
}
