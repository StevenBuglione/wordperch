use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::{Context, Scenario};
use crate::client::{As, Payload, Reply, fnv};
use crate::json::Lookup as _;

const SETTINGS: &str = "/api/v2/admin/settings";
const UNREADABLE_PROVIDER: &str = "5ef03d00-0000-4000-8000-000000000002";
const ROUTER: &str = "openrouter/auto:free";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "stored state that doesn't read answers its exception",
            run: unreadable,
        },
        Scenario {
            name: "turning readers' OpenRouter on with a route that can't be built answers its exception",
            run: unbuildable_route,
        },
    ]
}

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
    let target = format!("/api/v2/me/ai/threads/{UNREADABLE_PROVIDER}");
    let thread = cx.client.thrown(Method::GET, cx.reader(), &target, Payload::None)?;
    thrown(
        &thread,
        "Unexpected JSON token at offset 0: Expected start of the object '{', but had '[' instead at path: $\n\
         JSON input: [\"lantern\",\"lantern\",\"lantern\".....",
    )
}

fn unbuildable_route(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    let before = cx.client.get(As::Cookie(&owner), SETTINGS)?.expect(200)?;
    let kept: Value = before.json()?.at("readerOpenCode").clone();
    let model = kept.at("freeModel").as_str().context("no free model")?.to_owned();
    let change = |open_code: Value| {
        let body = json!({ "readerOpenCode": open_code });
        cx.client
            .thrown(Method::PUT, As::Cookie(&owner), SETTINGS, Payload::Json(&body))
    };
    thrown(&change(json!({"on": true, "freeModel": ROUTER}))?, "model")?;
    let written = cx.client.get(As::Cookie(&owner), SETTINGS)?.expect(200)?;
    ensure!(
        *written.json()?.at("readerOpenCode") == json!({"on": true, "freeModel": ROUTER, "fixed": false}),
        "{}",
        written.json()?
    );
    let body = json!({"readerOpenCode": {"on": kept.at("on"), "freeModel": model}});
    let restored = cx.client.put(As::Cookie(&owner), SETTINGS, &body)?.expect(200)?;
    ensure!(*restored.json()?.at("readerOpenCode") == kept, "{}", restored.json()?);
    Ok(())
}
