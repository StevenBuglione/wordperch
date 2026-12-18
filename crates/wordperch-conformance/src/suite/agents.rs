//! The owner's agent runtime (#268, M8 slice 5): the engine and each agent program's readiness, the manual update
//! and the rollback. The servers start without `XDG_RUNTIME_DIR` (`tests/integration/intelligence_demo.py` gives them
//! only `HOME`, `PATH` and `LANG`), so they look only at the rootful places, find no engine agents may use and have
//! nothing to update or roll back. The views with an engine are checked against Kotlin's own in
//! `tests/fixtures/intelligence/runtime.json`.

use anyhow::ensure;
use reqwest::Method;
use serde_json::{Value, json};

use super::{Context, Scenario, refused};
use crate::client::As;

const RUNTIME: &str = "/api/v2/admin/agent-runtime";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![Scenario {
        name: "the agent runtime is the owner's, and without an engine nothing updates",
        run: runtime,
    }]
}

fn runtime(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    let owner = As::Cookie(&owner);
    let view = cx.client.get(owner, RUNTIME)?.expect(200)?;
    let view = view.json()?;
    ensure!(
        view["engine"].is_null() && view["unavailable"].is_string(),
        "no engine is found: {view}"
    );
    let claude = view["harnesses"]
        .as_array()
        .and_then(|h| h.iter().find(|h| h["id"] == "claude"))
        .cloned()
        .unwrap_or(Value::Null);
    ensure!(claude["state"] == "needs_engine", "Claude needs an engine: {view}");
    ensure!(view["egress"] == json!([]), "no proxies without an engine: {view}");
    for program in ["claude", "openrouter", "Claude", "no_such", &"a".repeat(33)] {
        for action in ["update", "rollback"] {
            let target = format!("{RUNTIME}/{program}/{action}");
            refused(&cx.client.post(owner, &target, &json!({}))?, 404, "harness_not_found")?;
        }
    }
    // Encoded names are decoded before they are checked; another site's page is not refused by these routes.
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
