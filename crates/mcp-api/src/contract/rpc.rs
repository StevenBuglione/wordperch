use serde_json::{Value, json};
use wordperch_core::db::Db;

use super::{field, held, names, parsed, some};
use crate::json::{Json, JsonCalls};
use crate::rpc::{
    AI_OFF, Arguments, Bad, CROSS_SITE, Call, Caller, MAX_BODY, Outcome, POST_ONLY, REALM, Reply, Rpc, SERVER_VERSION,
    UNAUTHORIZED,
};
use crate::tools::{Offers, Tool, Tools};

const PARSE_ERROR: i64 = -32_700;
const INVALID_REQUEST: i64 = -32_600;
const METHOD_NOT_FOUND: i64 = -32_601;
const INVALID_PARAMS: i64 = -32_602;
const NOT_JSON_RPC: &str = "Not a JSON-RPC 2.0 message.";
const TURN: Caller<'_> = Caller::Turn {
    offers: Offers {
        nothing: false,
        book: true,
        acts: false,
        chats: false,
        passage: false,
        project: false,
        pages: false,
        helpers: false,
    },
    live: &[],
};
const OPEN_TURN: Caller<'_> = Caller::Turn {
    offers: Offers {
        nothing: false,
        book: false,
        acts: false,
        chats: false,
        passage: false,
        project: false,
        pages: false,
        helpers: false,
    },
    live: &[],
};
const READER: Caller<'_> = Caller::Agent { allow_changes: false };
const CHANGES: Caller<'_> = Caller::Agent { allow_changes: true };
const SUPPORTED: &str = "2025-06-18";
const PING: &str = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;

fn ask<D, M>(caller: Caller<'_>, text: &str) -> Outcome
where
    D: Db,
    M: Rpc<D> + JsonCalls<D>,
{
    M::handle(None, false, &M::parse(text.as_bytes()), caller)
}

fn reply(step: &str, outcome: Outcome) -> Result<Reply, String> {
    match outcome {
        Outcome::Reply(reply) => Ok(reply),
        Outcome::Call(call) => held::<Reply, _>(step, Err(call)),
    }
}

fn call(step: &str, outcome: Outcome) -> Result<Call, String> {
    match outcome {
        Outcome::Call(call) => Ok(call),
        Outcome::Reply(reply) => held::<Call, _>(step, Err(reply)),
    }
}

fn body(step: &str, reply: &Reply) -> Result<Value, String> {
    parsed(step, some(step, reply.body.as_deref())?)
}

fn failed(step: &str, reply: &Reply, (status, code): (u16, i64), id: &Value, message: &str) -> Result<(), String> {
    assert_eq!(reply.status, status, "{step}: {reply:?}");
    let body = body(step, reply)?;
    assert_eq!(field(&body, "/jsonrpc"), "2.0", "{step}");
    assert_eq!(&field(&body, "/id"), id, "{step}");
    assert_eq!(field(&body, "/error/code"), code, "{step}");
    assert_eq!(field(&body, "/error/message"), message, "{step}");
    Ok(())
}

fn refused_as<D, M>(
    step: &str,
    caller: Caller<'_>,
    text: &str,
    kind: (u16, i64),
    id: &Value,
    message: &str,
) -> Result<(), String>
where
    D: Db,
    M: Rpc<D> + JsonCalls<D>,
{
    failed(step, &reply(step, ask::<D, M>(caller, text))?, kind, id, message)?;
    Ok(())
}

fn answer<D, M>(step: &str, caller: Caller<'_>, text: &str) -> Result<Value, String>
where
    D: Db,
    M: Rpc<D> + JsonCalls<D>,
{
    let reply = reply(step, ask::<D, M>(caller, text))?;
    assert_eq!(reply.status, 200, "{step}: {reply:?}");
    let body = body(step, &reply)?;
    assert_eq!(field(&body, "/jsonrpc"), "2.0", "{step}");
    assert_eq!(field(&body, "/error"), Value::Null, "{step}: {body}");
    Ok(body)
}

fn listed<D, M>(caller: Caller<'_>) -> Result<Vec<String>, String>
where
    D: Db,
    M: Rpc<D> + JsonCalls<D>,
{
    let body = answer::<D, M>(
        "list tools",
        caller,
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
    )?;
    Ok(names(&field(&body, "/result")))
}

fn calling(id: i32, name: &str) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name } }).to_string()
}

fn bad<T>(message: &str) -> Result<T, Bad> {
    Err(Bad::Arguments(message.to_owned()))
}

fn initialize<D, M>(caller: Caller<'_>, version: &str) -> Result<Value, String>
where
    D: Db,
    M: Rpc<D> + JsonCalls<D>,
{
    let text = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": { "protocolVersion": version },
    });
    Ok(field(
        &answer::<D, M>("initialize", caller, &text.to_string())?,
        "/result",
    ))
}

fn unoffered<D, M>(caller: Caller<'_>, first: i32, tools: &[&String]) -> Result<(), String>
where
    D: Db,
    M: Rpc<D> + JsonCalls<D>,
{
    for (id, name) in (first..).zip(tools) {
        let message = format!("Unknown tool: {name}");
        refused_as::<D, M>(
            name,
            caller,
            &calling(id, name),
            (200, INVALID_PARAMS),
            &json!(id),
            &message,
        )?;
    }
    Ok(())
}

pub fn malformed_requests_get_json_rpc_errors<D, M>(_db: &D::Conn) -> Result<(), String>
where
    D: Db,
    M: Rpc<D> + JsonCalls<D>,
{
    let old = M::handle(Some("1999-01-01"), false, &M::parse(PING.as_bytes()), READER);
    failed(
        "an unsupported version",
        &reply("an unsupported version", old)?,
        (400, INVALID_REQUEST),
        &Value::Null,
        "Unsupported MCP protocol version 1999-01-01.",
    )?;
    let large = M::handle(Some(SUPPORTED), true, &M::parse(PING.as_bytes()), READER);
    failed(
        "a body over the limit",
        &reply("a body over the limit", large)?,
        (413, INVALID_REQUEST),
        &Value::Null,
        "The request is too large.",
    )?;
    assert_eq!(MAX_BODY, 64 * 1024);
    let deep = format!("{}{}", "[".repeat(300), "]".repeat(300));
    for (step, text) in [("not JSON", "{nope"), ("too deep", deep.as_str())] {
        refused_as::<D, M>(
            step,
            READER,
            text,
            (400, PARSE_ERROR),
            &Value::Null,
            "The body isn't JSON.",
        )?;
    }
    let batch = format!("[{PING}]");
    let batches = "Batches aren't supported.";
    refused_as::<D, M>("a batch", READER, &batch, (400, INVALID_REQUEST), &Value::Null, batches)?;
    for (step, text, id) in [
        ("no version", r#"{"id":4,"method":"ping"}"#, json!(4)),
        (
            "an old version",
            r#"{"jsonrpc":"1.0","id":"x","method":"ping"}"#,
            json!("x"),
        ),
        ("no method or id", r#"{"jsonrpc":"2.0"}"#, Value::Null),
        ("a bare string", r#""ping""#, Value::Null),
    ] {
        refused_as::<D, M>(step, READER, text, (400, INVALID_REQUEST), &id, NOT_JSON_RPC)?;
    }
    for (step, text) in [
        (
            "a notification",
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        ),
        ("an object id", r#"{"jsonrpc":"2.0","id":{"a":1},"method":"ping"}"#),
    ] {
        let quiet = reply(step, ask::<D, M>(READER, text))?;
        assert_eq!(
            quiet,
            Reply {
                status: 202,
                body: None
            },
            "{step}"
        );
    }
    Ok(())
}

pub fn unknown_methods_tools_and_ids_get_json_rpc_errors<D, M>(_db: &D::Conn) -> Result<(), String>
where
    D: Db,
    M: Rpc<D> + JsonCalls<D>,
{
    let unknown = r#"{"jsonrpc":"2.0","id":5,"method":"tools/explode"}"#;
    let missing = "Method not found: tools/explode";
    refused_as::<D, M>(
        "an unknown method",
        READER,
        unknown,
        (200, METHOD_NOT_FOUND),
        &json!(5),
        missing,
    )?;
    let nameless = r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{}}"#;
    let needs = "A tool call needs a name.";
    refused_as::<D, M>(
        "a nameless call",
        READER,
        nameless,
        (200, INVALID_PARAMS),
        &json!(6),
        needs,
    )?;
    let named = calling(7, "no_such_tool");
    let tool = "Unknown tool: no_such_tool";
    refused_as::<D, M>(
        "an unknown tool",
        READER,
        &named,
        (200, INVALID_PARAMS),
        &json!(7),
        tool,
    )?;
    let infinite = reply(
        "an infinite id",
        ask::<D, M>(READER, r#"{"jsonrpc":"2.0","id":1e400,"method":"ping"}"#),
    )?;
    assert_eq!(infinite.status, 500);
    assert!(
        some("the infinite id's message", infinite.body.as_deref())?
            .starts_with("Unexpected special floating-point value "),
        "{infinite:?}"
    );
    Ok(())
}

pub fn initialize_and_ping_answer_for_their_caller<D, M>(_db: &D::Conn) -> Result<(), String>
where
    D: Db,
    M: Rpc<D> + JsonCalls<D>,
{
    let agent = initialize::<D, M>(READER, SUPPORTED)?;
    assert_eq!(field(&agent, "/protocolVersion"), SUPPORTED);
    assert_eq!(field(&agent, "/serverInfo/name"), "wordperch");
    assert_eq!(field(&agent, "/serverInfo/version"), SERVER_VERSION.trim());
    assert_eq!(field(&agent, "/capabilities/tools/listChanged"), false);
    let instructions = field(&agent, "/instructions");
    assert!(instructions.as_str().is_some_and(|text| !text.is_empty()));
    let turn = initialize::<D, M>(TURN, SUPPORTED)?;
    assert_ne!(field(&turn, "/instructions"), instructions);
    let latest = initialize::<D, M>(READER, "1999-01-01")?;
    assert!(field(&latest, "/protocolVersion").is_string());
    assert_ne!(field(&latest, "/protocolVersion"), "1999-01-01");
    let pinged = answer::<D, M>("ping", TURN, r#"{"jsonrpc":"2.0","id":"p","method":"ping"}"#)?;
    assert_eq!(pinged, json!({ "jsonrpc": "2.0", "id": "p", "result": {} }));
    let list = answer::<D, M>("list", CHANGES, r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#)?;
    let tools = field(&list, "/result/tools");
    for tool in some("the tools", tools.as_array())? {
        assert!(field(tool, "/inputSchema").is_object(), "{tool}");
        let removes = field(tool, "/name")
            .as_str()
            .is_some_and(|name| name.starts_with("remove_"));
        assert_eq!(field(tool, "/annotations/destructiveHint"), removes, "{tool}");
        assert_eq!(field(tool, "/annotations/openWorldHint"), false, "{tool}");
    }
    Ok(())
}

pub fn a_tool_call_carries_its_id_and_arguments<D, M>(_db: &D::Conn) -> Result<(), String>
where
    D: Db,
    M: Rpc<D> + JsonCalls<D>,
{
    let reader = listed::<D, M>(READER)?;
    let name = some("a reader's tool", reader.first())?;
    let text = json!({
        "jsonrpc": "2.0",
        "id": "c",
        "method": "tools/call",
        "params": { "name": name, "arguments": { "query": "lantern", "limit": 3 } },
    });
    let mut asked = call("a tool call", ask::<D, M>(READER, &text.to_string()))?;
    assert_eq!(asked.id.as_deref(), Ok("\"c\""));
    assert_eq!(asked.tool.name, name.as_str());
    assert_eq!(
        asked.arguments,
        [
            ("query".to_owned(), Json::String("lantern".to_owned())),
            ("limit".to_owned(), Json::Literal("3".to_owned())),
        ]
    );
    let done = M::answered(&asked, r#"{"ok":true}"#);
    assert_eq!(done.status, 200);
    assert_eq!(
        body("the answer", &done)?,
        json!({ "jsonrpc": "2.0", "id": "c", "result": { "ok": true } })
    );
    asked.id = Err("The id can't be written.".to_owned());
    assert_eq!(
        M::answered(&asked, "{}"),
        Reply::new(500, "The id can't be written.".to_owned())
    );
    let loose = json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/call",
        "params": { "name": name, "arguments": ["not", "an", "object"] },
    });
    let bare = call("a call with listed arguments", ask::<D, M>(READER, &loose.to_string()))?;
    assert_eq!(bare.id.as_deref(), Ok("3"));
    assert_eq!(bare.arguments.len(), 0, "{:?}", bare.arguments);
    Ok(())
}

pub fn cross_site_and_unauthorized_calls_are_refused<D, M>(_db: &D::Conn) -> Result<(), String>
where
    D: Db,
    M: Rpc<D> + Tools<D>,
{
    assert!(M::same_site(
        "https://reader.example.test",
        Some("reader.example.test:8443")
    ));
    assert!(M::same_site("https://Reader.Example.Test", Some("READER.example.test")));
    assert!(!M::same_site(
        "https://elsewhere.example.test",
        Some("reader.example.test")
    ));
    assert!(!M::same_site("https://reader.example.test", None));
    assert!(!M::same_site("null", Some("reader.example.test")));
    for (step, text) in [
        ("post only", POST_ONLY),
        ("cross site", CROSS_SITE),
        ("unauthorized", UNAUTHORIZED),
        ("AI off", AI_OFF),
    ] {
        assert!(field(&parsed(step, text)?, "/error").is_string(), "{step}");
    }
    assert_eq!(field(&parsed("AI off", AI_OFF)?, "/error"), "permission_denied");
    assert!(REALM.starts_with("Bearer realm="));
    let reason = "agent_changes_off";
    let off = parsed("changes off", &M::refused(reason))?;
    assert_eq!(field(&off, "/isError"), true);
    assert_eq!(field(&off, "/structuredContent/error"), reason);
    assert_eq!(field(&off, "/structuredContent/message"), M::explain(reason));
    assert_eq!(field(&off, "/content/0/text"), M::explain(reason));
    Ok(())
}

pub fn callers_reach_only_the_tools_they_are_offered<D, M>(_db: &D::Conn) -> Result<(), String>
where
    D: Db,
    M: Rpc<D> + JsonCalls<D>,
{
    let reader = listed::<D, M>(READER)?;
    let changes = listed::<D, M>(CHANGES)?;
    let turn = listed::<D, M>(TURN)?;
    assert!(reader.iter().all(|name| changes.contains(name)));
    let writes: Vec<&String> = changes.iter().filter(|name| !reader.contains(name)).collect();
    let agent_only: Vec<&String> = changes.iter().filter(|name| !turn.contains(name)).collect();
    let turn_only: Vec<&String> = turn.iter().filter(|name| !changes.contains(name)).collect();
    for (step, tools) in [
        ("writes", &writes),
        ("agent only", &agent_only),
        ("turn only", &turn_only),
    ] {
        assert_ne!(tools.len(), 0, "{step}");
    }
    unoffered::<D, M>(READER, 10, &writes)?;
    for name in &writes {
        let allowed = call(name, ask::<D, M>(CHANGES, &calling(11, name)))?;
        assert!(allowed.tool.write, "{name}");
    }
    unoffered::<D, M>(TURN, 100, &agent_only)?;
    unoffered::<D, M>(CHANGES, 200, &turn_only)?;
    unoffered::<D, M>(READER, 300, &turn_only)?;
    let open = listed::<D, M>(OPEN_TURN)?;
    assert!(open.iter().all(|name| turn.contains(name)));
    let of_a_book: Vec<&String> = turn.iter().filter(|name| !open.contains(name)).collect();
    assert_ne!(of_a_book.len(), 0);
    for name in of_a_book {
        call(name, ask::<D, M>(OPEN_TURN, &calling(12, name)))?;
    }
    Ok(())
}

pub fn tool_results_and_refusals_are_wrapped<D, M>(_db: &D::Conn) -> Result<(), String>
where
    D: Db,
    M: Rpc<D> + Tools<D>,
{
    let structured = r#"{"books":[{"id":"book-lantern"}]}"#;
    let result = parsed("a result", &M::result(structured))?;
    assert_eq!(field(&result, "/isError"), false);
    assert_eq!(field(&result, "/content/0/type"), "text");
    assert_eq!(field(&result, "/content/0/text"), structured);
    assert_eq!(
        field(&result, "/structuredContent"),
        parsed("the structure", structured)?
    );
    let plain = parsed("a plain error", &M::tool_error("No such shelf.", None))?;
    assert_eq!(
        plain,
        json!({ "content": [{ "type": "text", "text": "No such shelf." }], "isError": true })
    );
    let reasoned = parsed(
        "a reasoned error",
        &M::tool_error("No such shelf.", Some("shelf_missing")),
    )?;
    assert_eq!(
        field(&reasoned, "/structuredContent"),
        json!({ "error": "shelf_missing", "message": "No such shelf." })
    );
    assert_eq!(field(&reasoned, "/isError"), true);
    let away = parsed("the library away", &M::library_unavailable())?;
    assert_eq!(field(&away, "/structuredContent/error"), "library_unavailable");
    assert_eq!(field(&away, "/isError"), true);
    for reason in ["book_not_found", "passage_not_read", "passage_allowance_used"] {
        let explained = M::explain(reason);
        assert!(!explained.is_empty() && explained != reason, "{reason}");
        let refused = parsed(reason, &M::refused(reason))?;
        assert_eq!(field(&refused, "/structuredContent/error"), reason);
        assert_eq!(field(&refused, "/content/0/text"), explained);
    }
    Ok(())
}

pub fn tool_arguments_are_checked_against_their_schema<D, M>(_db: &D::Conn) -> Result<(), String>
where
    D: Db,
    M: Rpc<D>,
{
    let tool = Tool {
        name: "synthetic",
        title: "Synthetic",
        description: "A synthetic tool.".to_owned(),
        write: false,
        schema: json!({ "type": "object", "properties": { "query": {}, "limit": {}, "exact": {} } }),
        idempotent: true,
        removes: false,
    };
    let values = [
        ("query".to_owned(), Json::String("  ".to_owned())),
        ("limit".to_owned(), Json::Literal("30".to_owned())),
        ("exact".to_owned(), Json::Literal("TRUE".to_owned())),
    ];
    let unknown = [("shelf".to_owned(), Json::Null)];
    assert_eq!(
        Arguments::new(&unknown, &tool).err(),
        Some(Bad::Arguments("Unknown argument: shelf".to_owned()))
    );
    let arguments = held("arguments", Arguments::new(&values, &tool))?;
    assert_eq!(arguments.string("query", 10), Ok(Some("  ".to_owned())));
    assert_eq!(arguments.string("query", 1), bad("query is longer than 1 characters."));
    assert_eq!(arguments.required("query", 10), bad("query is required."));
    assert_eq!(arguments.int("limit", 1, 50), Ok(Some(30)));
    assert_eq!(arguments.int("limit", 1, 20), bad("limit must be from 1 to 20."));
    assert_eq!(arguments.int("query", 1, 20), bad("query must be a whole number."));
    assert_eq!(arguments.flag("exact"), Ok(Some(true)));
    assert_eq!(arguments.flag("limit"), bad("limit must be true or false."));
    assert_eq!(arguments.int("missing", 1, 20), Ok(None));
    let listed = tool.listed();
    assert_eq!(field(&listed, "/annotations/readOnlyHint"), true);
    assert_eq!(field(&listed, "/annotations/idempotentHint"), true);
    let mut properties = tool.properties();
    properties.sort_unstable();
    assert_eq!(properties, ["exact", "limit", "query"]);
    Ok(())
}
