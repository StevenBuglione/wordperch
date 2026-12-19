use anyhow::ensure;
use reqwest::Method;
use serde_json::{Value, json};

use super::{Context, Scenario, refused};
use crate::client::As;
use crate::json::Lookup as _;

const RUNTIME: &str = "/api/v2/admin/agent-runtime";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![Scenario {
        name: "the agent runtime is the owner's, and with no agent program installed nothing updates",
        run: runtime,
    }]
}

fn runtime(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    let owner = As::Cookie(&owner);
    let view = cx.client.get(owner, RUNTIME)?.expect(200)?;
    let view = view.json()?;
    let claude = view
        .at("harnesses")
        .as_array()
        .and_then(|h| h.iter().find(|h| h.at("id") == "claude"))
        .cloned()
        .unwrap_or(Value::Null);
    if view.at("engine").is_null() {
        ensure!(view.at("unavailable").is_string(), "no engine, and why: {view}");
        ensure!(claude.at("state") == "needs_engine", "Claude needs an engine: {view}");
    } else {
        let rootless = *view.at("engine").at("rootless") == json!(true);
        ensure!(
            view.at("warning").is_string() != rootless,
            "a rootful engine is warned about: {view}"
        );
        ensure!(claude.at("state") == "not_installed", "Claude is not installed: {view}");
    }
    ensure!(claude.at("installed").is_null(), "no Claude image: {view}");
    ensure!(*view.at("egress") == json!([]), "no proxies before a run: {view}");
    for program in ["claude", "openrouter", "Claude", "no_such", &"a".repeat(33)] {
        for action in ["update", "rollback"] {
            let target = format!("{RUNTIME}/{program}/{action}");
            refused(&cx.client.post(owner, &target, &json!({}))?, 404, "harness_not_found")?;
        }
    }
    let target = format!("{RUNTIME}/cl%61ude/update");
    refused(&cx.client.post(owner, &target, &json!({}))?, 404, "harness_not_found")?;
    let foreign = [("Origin", "https://elsewhere.example")];
    let target = format!("{RUNTIME}/claude/rollback");
    let reply = cx.client.send(Method::POST, owner, &target, None, &foreign)?;
    refused(&reply, 404, "harness_not_found")?;
    for who in [cx.reader(), As::Nobody] {
        refused(&cx.client.get(who, RUNTIME)?, 403, "owner_required")?;
        for action in ["update", "rollback"] {
            let target = format!("{RUNTIME}/claude/{action}");
            refused(&cx.client.post(who, &target, &json!({}))?, 403, "owner_required")?;
        }
    }
    Ok(())
}
