//! WordPerch's MCP server for a reader's own agents (#109, #268): JSON-RPC by hand ([`Client::mcp`]), so every reply
//! is compared byte for byte, then the official client (`wordperch_testkit::mcp::Agent`) to show a real agent gets
//! along with it. Tokens are made and revoked through Settings' routes, as a reader makes them.
//!
//! Between them the exchanges cover the protocol's checks in order, every tool with good and bad arguments, the
//! spoiler fence on book text (what the reader read, the per-call and daily allowance, private books), the changes
//! an allowed token makes and their log, revoked and unknown tokens, a reader the owner turned AI off for, and the
//! `Authorization` headers the route refuses. Nothing here runs a model or an agent program.
//!
//! [`Client::mcp`]: crate::client::Client::mcp

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::{Context, Scenario, refused};
use crate::client::{As, NO_ORIGIN, Payload, Reply};

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "an agent's token speaks MCP",
            run: protocol,
        },
        Scenario {
            name: "an agent reads the library within the fence",
            run: reading,
        },
        Scenario {
            name: "an agent allowed changes adds notes and bookmarks",
            run: changes,
        },
        Scenario {
            name: "MCP refuses revoked tokens and readers without AI",
            run: refusals,
        },
        Scenario {
            name: "the MCP client connects",
            run: client,
        },
    ]
}

/// Late: it leaves the agents' bucket empty for up to a minute.
pub(super) fn limit_scenario() -> Scenario {
    Scenario {
        name: "agents run out after 300 a minute",
        run: exhaustion,
    }
}

const AGENTS: &str = "/api/v2/me/agents";

/// A token of the reader's for an agent, made once per server: its secret and ID.
fn token(cx: &Context<'_>, changes: bool) -> anyhow::Result<(String, String)> {
    let (secret_key, id_key) = if changes {
        ("agent-changes", "agent-changes-id")
    } else {
        ("agent", "agent-id")
    };
    if let (Some(secret), Some(id)) = (cx.state.get(secret_key), cx.state.get(id_key)) {
        return Ok((secret, id));
    }
    let label = if changes {
        "Conformance editor"
    } else {
        "Conformance reader"
    };
    let made = make(cx, &json!({"label": label, "allowChanges": changes}))?;
    let body = made.json()?;
    let secret = body["secret"].as_str().context("a new token's secret")?.to_owned();
    let id = body["token"]["id"].as_str().context("a new token's id")?.to_owned();
    cx.state.set(secret_key, secret.clone());
    cx.state.set(id_key, id.clone());
    Ok((secret, id))
}

/// Makes a token, then waits for the next second: tokens made in one second list in the order of their random IDs.
fn make(cx: &Context<'_>, input: &Value) -> anyhow::Result<Reply> {
    let made = cx.client.post(cx.reader(), AGENTS, input)?.expect(201)?;
    let into = SystemTime::now().duration_since(UNIX_EPOCH)?.subsec_millis();
    std::thread::sleep(Duration::from_millis(u64::from(1000 - into) + 10));
    Ok(made)
}

fn reader_token(cx: &Context<'_>) -> anyhow::Result<String> {
    token(cx, false).map(|(secret, _)| secret)
}

fn rpc(id: u32, method: &str, params: &Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
}

/// `tools/call` with these arguments.
pub(super) fn call(cx: &Context<'_>, token: &str, name: &str, arguments: &Value) -> anyhow::Result<Reply> {
    let message = rpc(7, "tools/call", &json!({"name": name, "arguments": arguments}));
    cx.client.mcp(Some(token), &message, &[])?.expect(200)
}

/// A tool's structured result, once it succeeded.
pub(super) fn result(reply: &Reply) -> anyhow::Result<Value> {
    let result = &reply.json()?["result"];
    ensure!(result["isError"] == false, "the tool failed: {result}");
    Ok(result["structuredContent"].clone())
}

/// A tool's refusal, with its reason.
pub(super) fn failed(reply: &Reply, reason: &str) -> anyhow::Result<()> {
    let result = &reply.json()?["result"];
    ensure!(
        result["isError"] == true && result["structuredContent"]["error"] == reason,
        "expected {reason}: {result}"
    );
    Ok(())
}

/// A tool's error about its arguments: no reason, only the text.
fn wrong(reply: &Reply, text: &str) -> anyhow::Result<()> {
    let result = &reply.json()?["result"];
    ensure!(
        result["isError"] == true && result["content"][0]["text"] == text && result.get("structuredContent").is_none(),
        "expected {text:?}: {result}"
    );
    Ok(())
}

fn raw(cx: &Context<'_>, token: &str, body: &[u8]) -> anyhow::Result<Reply> {
    let bearer = format!("Bearer {token}");
    cx.client.send_payload(
        Method::POST,
        As::Nobody,
        "/mcp",
        Payload::Raw("application/json", body),
        &[
            NO_ORIGIN,
            ("Authorization", &bearer),
            ("Accept", "application/json, text/event-stream"),
        ],
    )
}

fn protocol(cx: &Context<'_>) -> anyhow::Result<()> {
    cx.pace("agents", 40)?;
    let (reader, _) = token(cx, false)?;
    let (editor, _) = token(cx, true)?;
    let hello =
        json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "c", "version": "1"}});
    let init = cx
        .client
        .mcp(Some(&reader), &rpc(1, "initialize", &hello), &[])?
        .expect(200)?;
    ensure!(
        init.json()?["result"]["protocolVersion"] == "2025-06-18",
        "{:?}",
        init.body
    );
    cx.client
        .mcp(
            Some(&reader),
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            &[],
        )?
        .expect(202)?;
    cx.client
        .mcp(Some(&reader), r#"{"jsonrpc":"2.0","id":1.5E0,"method":"ping"}"#, &[])?
        .expect(200)?;
    cx.client
        .mcp(Some(&reader), r#"{"jsonrpc":"2.0","id":{"a":1},"method":"ping"}"#, &[])?
        .expect(202)?;
    cx.client
        .mcp(
            Some(&reader),
            &rpc(2, "ping", &json!({})),
            &[("MCP-Protocol-Version", "2024-11-05")],
        )?
        .expect(400)?;
    for token in [&reader, &editor] {
        let list = cx
            .client
            .mcp(Some(token), &rpc(3, "tools/list", &json!({})), &[])?
            .expect(200)?;
        ensure!(
            list.json()?["result"]["tools"].as_array().is_some_and(|t| t.len() >= 8),
            "{:?}",
            list.body
        );
    }
    for message in [
        rpc(4, "resources/list", &json!({})),
        rpc(5, "tools/call", &json!({})),
        rpc(6, "tools/call", &json!({"name": "rm_rf"})),
        rpc(7, "tools/call", &json!({"name": "create_note", "arguments": {}})),
        r#"{"jsonrpc":"2.0","id":8,"method":5}"#.to_owned(),
    ] {
        cx.client.mcp(Some(&reader), &message, &[])?.expect(200)?;
    }
    // Bodies refused, and bodies kotlinx reads in its own way (the server answers those as Kotlin did).
    for message in [
        "{nope",
        "[]",
        r#"[{"jsonrpc":"2.0","id":1,"method":"ping"}]"#,
        r#"{"jsonrpc":"1.0","id":1}"#,
        "42",
        "",
        "[1]2]",
    ] {
        cx.client.mcp(Some(&reader), message, &[])?.expect(400)?;
    }
    cx.client
        .mcp(Some(&reader), r#"{"jsonrpc":"2.0","id":01,"method":"ping"}"#, &[])?;
    cx.client.mcp(
        Some(&reader),
        r#"{"jsonrpc":"2.0","id":1,"method":"ping","params":{"a":1,"a":2}}"#,
        &[],
    )?;
    raw(cx, &reader, b"\"\xff\"")?;
    let over = format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"ping","pad":"{}"}}"#,
        "x".repeat(65_536)
    );
    raw(cx, &reader, over.as_bytes())?.expect(413)?;
    cx.client
        .mcp(
            Some(&reader),
            &rpc(9, "ping", &json!({})),
            &[("Origin", "https://elsewhere.example")],
        )?
        .expect(403)?;
    origins(cx, &reader)?;
    cx.client
        .send(Method::GET, As::Bearer(&reader), "/mcp", None, &[NO_ORIGIN])?
        .expect(405)?;
    cx.client
        .send(Method::DELETE, As::Nobody, "/mcp", None, &[NO_ORIGIN])?
        .expect(405)?;
    Ok(())
}

/// `Origin`'s host as `java.net.URI` reads it: the server's own address (an IP address here) and one with user
/// information pass; another address, an IPv6 one, one with a trailing dot and an opaque `null` don't (most of these
/// once reached the fallback's bare 500).
fn origins(cx: &Context<'_>, reader: &str) -> anyhow::Result<()> {
    let own = cx.client.origin.clone();
    let host = own.split_once("//").map_or("", |(_, h)| h).to_owned();
    let with_user = format!("http://someone@{host}");
    for (origin, status) in [
        (own.as_str(), 200),
        (with_user.as_str(), 200),
        ("http://127.0.0.2:1", 403),
        ("http://[::1]:1", 403),
        ("http://127.0.0.1.", 403),
        ("null", 403),
    ] {
        cx.client
            .mcp(Some(reader), &rpc(10, "ping", &json!({})), &[("Origin", origin)])?
            .expect(status)?;
    }
    Ok(())
}

fn reading(cx: &Context<'_>) -> anyhow::Result<()> {
    cx.pace("agents", 40)?;
    let (reader, _) = token(cx, false)?;
    let book = cx.book;
    let shelf = result(&call(cx, &reader, "search_library", &json!({}))?)?;
    let title = shelf["books"][0]["title"]
        .as_str()
        .context("a book on the shelf")?
        .to_owned();
    result(&call(cx, &reader, "search_library", &json!({"query": title}))?)?;
    result(&call(cx, &reader, "search_library", &json!({"status": "reading"}))?)?;
    wrong(
        &call(cx, &reader, "search_library", &json!({"status": "lost"}))?,
        "Unknown status: lost",
    )?;
    wrong(
        &call(cx, &reader, "search_library", &json!({"query": 5}))?,
        "query must be a string.",
    )?;
    wrong(
        &call(cx, &reader, "search_library", &json!({"query": "x".repeat(101)}))?,
        "query is longer than 100 characters.",
    )?;
    wrong(
        &call(cx, &reader, "search_library", &json!({"shelf": 1}))?,
        "Unknown argument: shelf",
    )?;
    let page = result(&call(cx, &reader, "get_book", &json!({"book_id": book}))?)?;
    ensure!(
        page["sections"].as_array().is_some_and(|s| !s.is_empty()),
        "the book's sections: {page}"
    );
    result(&call(cx, &reader, "get_reading_position", &json!({"book_id": book}))?)?;
    for tool in ["get_book", "get_reading_position"] {
        failed(&call(cx, &reader, tool, &json!({"book_id": "nope"}))?, "book_not_found")?;
        wrong(&call(cx, &reader, tool, &json!({}))?, "book_id is required.")?;
        wrong(
            &call(cx, &reader, tool, &json!({"book_id": 7}))?,
            "book_id must be a string.",
        )?;
    }
    result(&call(cx, &reader, "list_notes", &json!({}))?)?;
    let highlights = result(&call(
        cx,
        &reader,
        "list_highlights",
        &json!({"book_id": book, "limit": 5}),
    )?)?;
    wrong(
        &call(cx, &reader, "list_notes", &json!({"limit": 0}))?,
        "limit must be from 1 to 100.",
    )?;
    call(cx, &reader, "list_notes", &json!({"limit": 1.0}))?;
    if let Some(note) = highlights["highlights"][0]["id"].as_str() {
        result(&call(cx, &reader, "get_note", &json!({"note_id": note}))?)?;
    }
    failed(
        &call(cx, &reader, "get_note", &json!({"note_id": "nope"}))?,
        "note_not_found",
    )?;
    call(cx, &reader, "list_notes", &json!({"book_id": "nope"}))?;
    call(cx, &reader, "list_highlights", &json!({"book_id": " "}))?;
    passages(cx, &reader)?;
    result(&call(
        cx,
        &reader,
        "get_study_cards",
        &json!({"due_only": true, "limit": 3}),
    )?)?;
    wrong(
        &call(cx, &reader, "get_study_cards", &json!({"due_only": 1}))?,
        "due_only must be true or false.",
    )?;
    // What the agent did is the reader's to see.
    cx.client.get(cx.reader(), AGENTS)?.expect(200)?;
    Ok(())
}

/// The fence: what the reader has read, a page at a time, until the day's allowance for the book runs out.
fn passages(cx: &Context<'_>, token: &str) -> anyhow::Result<()> {
    let book = cx.book;
    wrong(
        &call(cx, token, "get_passage", &json!({"book_id": book}))?,
        "section is required.",
    )?;
    wrong(
        &call(cx, token, "get_passage", &json!({"book_id": book, "section": "0"}))?,
        "section must be a whole number.",
    )?;
    call(cx, token, "get_passage", &json!({"book_id": book, "section": 99_999}))?;
    call(
        cx,
        token,
        "get_passage",
        &json!({"book_id": book, "section": 0, "offset": 9_999_999}),
    )?;
    for (section, offset) in [(0, 0), (0, 40), (1, 0), (2, 0)] {
        call(
            cx,
            token,
            "get_passage",
            &json!({"book_id": book, "section": section, "offset": offset, "length": 40}),
        )?;
    }
    // Up to 12,000 characters a day: the long pages run it out wherever the reader's reading reaches.
    for section in 0..8 {
        call(
            cx,
            token,
            "get_passage",
            &json!({"book_id": book, "section": section, "length": 2000}),
        )?;
    }
    Ok(())
}

fn changes(cx: &Context<'_>) -> anyhow::Result<()> {
    cx.pace("agents", 20)?;
    let (reader, _) = token(cx, false)?;
    let (editor, _) = token(cx, true)?;
    let book = cx.book;
    let unknown = call(cx, &reader, "add_bookmark", &json!({"book_id": book}))?;
    ensure!(unknown.json()?["error"]["code"] == -32_602, "{:?}", unknown.body);
    failed(
        &call(
            cx,
            &editor,
            "create_note",
            &json!({"book_id": book, "quote": "ab", "note": "x"}),
        )?,
        "invalid_note",
    )?;
    failed(
        &call(
            cx,
            &editor,
            "create_note",
            &json!({"book_id": book, "quote": "words nobody wrote here", "note": "x"}),
        )?,
        "passage_not_read",
    )?;
    wrong(
        &call(cx, &editor, "create_note", &json!({"book_id": book, "quote": "abcd"}))?,
        "note is required.",
    )?;
    // A quote from what the reader has read, as the agent found it.
    let page = call(
        cx,
        &editor,
        "get_passage",
        &json!({"book_id": book, "section": 0, "length": 30}),
    )?;
    let read = page.json()?["result"]["structuredContent"]["text"]
        .as_str()
        .map(str::to_owned);
    if let Some(quote) = read.filter(|q| q.trim().chars().count() >= 4) {
        let note = json!({"book_id": book, "quote": quote.trim(), "note": "The agent's words."});
        result(&call(cx, &editor, "create_note", &note)?)?;
        result(&call(
            cx,
            &editor,
            "add_bookmark",
            &json!({"book_id": book, "quote": quote.trim()}),
        )?)?;
    }
    call(cx, &editor, "add_bookmark", &json!({"book_id": book}))?;
    failed(
        &call(cx, &editor, "add_bookmark", &json!({"book_id": book, "quote": "xy"}))?,
        "invalid_bookmark",
    )?;
    cx.client.get(cx.reader(), AGENTS)?.expect(200)?;
    Ok(())
}

fn refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    cx.pace("agents", 20)?;
    let (editor, _) = token(cx, true)?;
    let ping = rpc(1, "ping", &json!({}));
    // A revoked token, an unknown one and a turn's no server minted.
    let made = make(cx, &json!({"label": "Conformance gone"}))?;
    let gone = made.json()?["secret"].as_str().context("a secret")?.to_owned();
    let id = made.json()?["token"]["id"].as_str().context("an id")?.to_owned();
    cx.client.mcp(Some(&gone), &ping, &[])?.expect(200)?;
    cx.client.delete(cx.reader(), &format!("{AGENTS}/{id}"))?.expect(204)?;
    cx.client.mcp(Some(&gone), &ping, &[])?.expect(401)?;
    cx.client
        .mcp(Some(&format!("wpt_{}", "B".repeat(43))), &ping, &[])?
        .expect(401)?;
    cx.client.mcp(None, &ping, &[])?.expect(401)?;
    // Any other `Authorization` reaches the route, which refuses it with its realm.
    for other in ["Basic d3A6eA==", "Bearer nope", "Digest x", "bearer", "Basic"] {
        let refused = cx.client.mcp(None, &ping, &[("Authorization", other)])?.expect(401)?;
        ensure!(
            refused.header_values("www-authenticate") == ["Bearer realm=\"WordPerch agents\""],
            "{other}: no realm"
        );
    }
    let key = format!("Bearer wpk_{}", "C".repeat(43));
    ensure!(
        cx.client.mcp(None, &ping, &[("Authorization", &key)])?.status == 401,
        "a made-up API key opened MCP"
    );
    cx.client
        .mcp(Some(&reader_token(cx)?), &ping, &[("Authorization", "Bearer x")])?;
    // The owner turns AI off for the reader: their agents stop, and start again with it.
    let me = cx.client.get(cx.reader(), "/api/v2/me")?.expect(200)?;
    let page = format!("/api/v2/admin/readers/{}/permissions", super::text(me.json()?, "id")?);
    let owner = cx.owner_cookie();
    let off = json!({"libraries": null, "download": true, "upload": true, "metadata": true, "intelligence": false,
        "dailyRequests": null, "monthlyRequests": null});
    cx.client.put(As::Cookie(&owner), &page, &off)?.expect(200)?;
    let denied = cx.client.mcp(Some(&editor), &ping, &[]);
    cx.client.delete(As::Cookie(&owner), &page)?.expect(200)?;
    denied?.expect(403)?;
    cx.client.mcp(Some(&editor), &ping, &[])?.expect(200)?;
    Ok(())
}

/// The official MCP client, unrecorded: its requests (a stream it asks for and is refused, say) are its own.
fn client(cx: &Context<'_>) -> anyhow::Result<()> {
    cx.pace("agents", 20)?;
    let (editor, _) = token(cx, true)?;
    let url = format!("{}/mcp", cx.client.origin);
    let book = cx.book.to_owned();
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    let (server, names, found, passage) = runtime.block_on(async move {
        let agent = wordperch_testkit::mcp::Agent::connect(&url, &editor).await?;
        let server = agent.server();
        let tools = agent.tools().await?;
        let names: Vec<String> = tools
            .iter()
            .filter_map(|t| t["name"].as_str().map(str::to_owned))
            .collect();
        let found = agent.call("search_library", json!({})).await?;
        let passage = agent
            .call("get_passage", json!({"book_id": book, "section": 0, "length": 10}))
            .await?;
        agent.close().await;
        Ok::<_, anyhow::Error>((server, names, found, passage))
    })?;
    ensure!(
        server["serverInfo"]["name"] == "wordperch",
        "the server's name: {server}"
    );
    ensure!(
        names.len() == 10 && names.iter().any(|n| n == "add_bookmark"),
        "the tools: {names:?}"
    );
    ensure!(found["isError"] == false, "search_library: {found}");
    ensure!(passage["content"][0]["type"] == "text", "get_passage: {passage}");
    // Recorded again from here: the window as the client left it.
    cx.client.mcp(None, &rpc(1, "ping", &json!({})), &[])?.expect(401)?;
    Ok(())
}

fn exhaustion(cx: &Context<'_>) -> anyhow::Result<()> {
    let left = cx.pace("agents", 1)?;
    let ping = rpc(1, "ping", &json!({}));
    let quiet = cx.client.unrecorded()?;
    for _ in 1..left {
        quiet.mcp(None, &ping, &[])?.expect(401)?;
    }
    cx.client.mcp(None, &ping, &[])?.expect(401)?;
    let window = cx.client.window("agents");
    ensure!(
        window.is_some_and(|w| w.remaining == 0 && w.limit == 300),
        "the window should be used up: {window:?}"
    );
    refused(&cx.client.mcp(None, &ping, &[])?, 429, "request_rate_limited")?;
    let (editor, _) = token(cx, true)?;
    refused(&cx.client.mcp(Some(&editor), &ping, &[])?, 429, "request_rate_limited")?;
    cx.client
        .send(Method::GET, As::Nobody, "/mcp", None, &[NO_ORIGIN])
        .map(|r| r.status)
        .and_then(|s| {
            ensure!(s == 429, "a GET waits too: {s}");
            Ok(())
        })
}
