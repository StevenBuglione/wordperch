use anyhow::ensure;
use reqwest::Method;
use serde_json::Value;

use super::{Context, Scenario};
use crate::client::{As, NO_ORIGIN, Talk};
use crate::json::Lookup as _;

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
    reply
        .at(key)
        .as_array()
        .is_some_and(|items| items.iter().any(|item| item.at("id") == id))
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
            line.at("type") == "snapshot"
        })?
        .expect(200)?;
    ensure!(
        stream.json()?.at("lines").at(0).at("type") == "snapshot",
        "the stream opens with a snapshot: {:?}",
        stream.body
    );
    cx.client
        .stream(As::Nobody, "/api/v2/me/ai/tasks/events", 1, 10, |_| true)?;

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

    let foreign = cx.client.websocket(
        cx.reader(),
        "/api/v2/me/voice/live",
        Some("https://elsewhere.example"),
        Talk {
            send: &[],
            frames: 4,
            seconds: 10,
        },
    )?;
    ensure!(
        foreign.json()?.at("frames").at(0).at("close") == 1008,
        "another site's page is closed: {:?}",
        foreign.body
    );
    let denied = cx.client.websocket(
        cx.reader(),
        "/api/v2/me/voice/live",
        None,
        Talk {
            send: &[],
            frames: 4,
            seconds: 20,
        },
    )?;
    ensure!(
        denied.json()?.at("frames").at(0).at("type") == "denied",
        "a reader without a voice is told so: {:?}",
        denied.body
    );
    Ok(())
}
