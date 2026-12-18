//! Where Kotlin answered with an exception of its own, which no `StatusPages` handler takes (#270, M10 slice S3d,
//! decision D5): Ktor's 500 with the exception's message as plain text. Rust reproduces these replies for stored
//! state that doesn't read and for the owner's change Kotlin couldn't build readers' routes from.
//!
//! `tests/integration/serve.py` seeds the state (`thrown_rows`, ids `5ef03d00-`): a reply kept for an operation that
//! is a list, not an object, and an archived conversation whose message names its provider with a long list. Each
//! reply is pinned to the bytes Kotlin sends: kotlinx's `JsonDecodingException` message, or `require`'s.
//!
//! None of these replies is one the contract declares, so they are compared but not judged
//! ([`crate::client::Client::thrown`]).

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::{Context, Scenario};
use crate::client::{As, Payload, Reply, fnv};

const SETTINGS: &str = "/api/v2/admin/settings";
/// The conversation whose one message names its provider with a list.
const UNREADABLE_PROVIDER: &str = "5ef03d00-0000-4000-8000-000000000002";
/// A free model readers' OpenCode can't run: OpenRouter's own router (`RouterRoute`'s `require(…) { "model" }`).
const ROUTER: &str = "openrouter/auto:free";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "stored state that doesn't read answers Kotlin's exception",
            run: unreadable,
        },
        Scenario {
            name: "turning readers' OpenRouter on with a route Kotlin can't build answers its exception",
            run: unbuildable_route,
        },
    ]
}

/// A 500 with `message` as Ktor writes an exception's.
pub(super) fn thrown(reply: &Reply, message: &str) -> anyhow::Result<()> {
    ensure!(
        reply.status == 500,
        "expected 500, got {} {:?}",
        reply.status,
        reply.body
    );
    ensure!(
        reply.header_values("content-type") == ["text/plain; charset=UTF-8"],
        "{:?}",
        reply.headers
    );
    ensure!(
        reply.raw == Some((message.len(), fnv(message.as_bytes()))),
        "expected {message:?}, got {:?}",
        reply.raw
    );
    Ok(())
}

fn unreadable(cx: &Context<'_>) -> anyhow::Result<()> {
    let body = json!({"query": "anything", "operationId": "thrown-operation"});
    let kept = cx.client.thrown(
        Method::POST,
        cx.reader(),
        "/api/v2/assistant/turns",
        Payload::Json(&body),
    )?;
    thrown(
        &kept,
        "Unexpected JSON token at offset 0: Expected start of the object '{', but had '[' instead at path: $\n\
         JSON input: [\"kept\"]",
    )?;
    // Past 200 characters the message shows 30 on either side of where reading stopped.
    let target = format!("/api/v2/me/ai/threads/{UNREADABLE_PROVIDER}");
    let thread = cx.client.thrown(Method::GET, cx.reader(), &target, Payload::None)?;
    thrown(
        &thread,
        "Unexpected JSON token at offset 0: Expected start of the object '{', but had '[' instead at path: $\n\
         JSON input: [\"lantern\",\"lantern\",\"lantern\".....",
    )
}

/// The server writes the change, then answers the exception Kotlin threw building readers' routes from it; the change
/// stays written.
fn unbuildable_route(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    let before = cx.client.get(As::Cookie(&owner), SETTINGS)?.expect(200)?;
    let kept: Value = before.json()?["readerOpenCode"].clone();
    let model = kept["freeModel"].as_str().context("no free model")?.to_owned();
    let change = |open_code: Value| {
        let body = json!({ "readerOpenCode": open_code });
        cx.client
            .thrown(Method::PUT, As::Cookie(&owner), SETTINGS, Payload::Json(&body))
    };
    thrown(&change(json!({"on": true, "freeModel": ROUTER}))?, "model")?;
    let written = cx.client.get(As::Cookie(&owner), SETTINGS)?.expect(200)?;
    ensure!(
        written.json()?["readerOpenCode"] == json!({"on": true, "freeModel": ROUTER, "fixed": false}),
        "{}",
        written.json()?
    );
    // As it was, the change answers as usual.
    let body = json!({"readerOpenCode": {"on": kept["on"], "freeModel": model}});
    let restored = cx.client.put(As::Cookie(&owner), SETTINGS, &body)?.expect(200)?;
    ensure!(restored.json()?["readerOpenCode"] == kept, "{}", restored.json()?);
    Ok(())
}
