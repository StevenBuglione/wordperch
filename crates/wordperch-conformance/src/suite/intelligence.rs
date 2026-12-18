//! Intelligence's plumbing (#268), before any of its routes move: the task stream, the MCP endpoint and the voice
//! WebSocket, read with the helpers later M8 scenarios use ([`Client::stream`], [`Client::mcp`],
//! [`Client::websocket`]), against the rows `tests/integration/serve.py` seeds (`ai_rows`). No model is set up, so
//! nothing here runs one.
//!
//! [`Client::stream`]: crate::client::Client::stream
//! [`Client::mcp`]: crate::client::Client::mcp
//! [`Client::websocket`]: crate::client::Client::websocket

use anyhow::ensure;
use reqwest::Method;
use serde_json::Value;

use super::{Context, Scenario};
use crate::client::{As, NO_ORIGIN};

fn ai(n: u8) -> String {
    format!("5eed7000-0000-4000-8000-0000000000{n:02}")
}

const PING: &str = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![Scenario {
        name: "the task stream, MCP and the voice socket answer",
        run: plumbing,
    }]
}

fn listed(reply: &Value, key: &str, id: &str) -> bool {
    reply[key]
        .as_array()
        .is_some_and(|items| items.iter().any(|item| item["id"] == id))
}

fn plumbing(cx: &Context<'_>) -> anyhow::Result<()> {
    let threads = cx.client.get(cx.reader(), "/api/v2/me/ai/threads")?.expect(200)?;
    ensure!(
        listed(threads.json()?, "threads", &ai(1)),
        "the seeded conversation is listed: {:?}",
        threads.body
    );
    let tasks = cx.client.get(cx.reader(), "/api/v2/me/ai/tasks")?.expect(200)?;
    ensure!(
        listed(tasks.json()?, "recent", &ai(21)),
        "the seeded task is listed: {:?}",
        tasks.body
    );
    let stream = cx
        .client
        .stream(cx.reader(), "/api/v2/me/ai/tasks/events", 1, 10, |line| {
            line["type"] == "snapshot"
        })?
        .expect(200)?;
    ensure!(
        stream.json()?["lines"][0]["type"] == "snapshot",
        "the stream opens with a snapshot: {:?}",
        stream.body
    );
    cx.client
        .stream(As::Nobody, "/api/v2/me/ai/tasks/events", 1, 10, |_| true)?;

    // An agent's endpoint: no token, a revoked one and a GET are refused before anything runs.
    cx.pace("agents", 4)?;
    cx.client.mcp(None, PING, &[])?.expect(401)?;
    cx.client
        .mcp(Some(&format!("wpa_{}", "A".repeat(43))), PING, &[])?
        .expect(401)?;
    cx.client
        .mcp(None, PING, &[("Origin", "https://elsewhere.example")])?
        .expect(403)?;
    cx.client
        .send(Method::GET, As::Nobody, "/mcp", None, &[NO_ORIGIN])?
        .expect(405)?;

    // The voice socket closes on a page from another site before reading anything, and tells a reader without a
    // voice account why.
    let foreign = cx.client.websocket(
        cx.reader(),
        "/api/v2/me/voice/live",
        Some("https://elsewhere.example"),
        &[],
        4,
        10,
    )?;
    ensure!(
        foreign.json()?["frames"][0]["close"] == 1008,
        "another site's page is closed: {:?}",
        foreign.body
    );
    let denied = cx
        .client
        .websocket(cx.reader(), "/api/v2/me/voice/live", None, &[], 4, 10)?;
    ensure!(
        denied.json()?["frames"][0]["type"] == "denied",
        "a reader without a voice is told so: {:?}",
        denied.body
    );
    Ok(())
}
