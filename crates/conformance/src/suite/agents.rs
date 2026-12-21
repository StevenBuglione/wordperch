use anyhow::ensure;
use reqwest::Method;
use serde_json::{Value, json};

use super::{Context, Scenario, refused};
use crate::client::As;
use crate::json::Lookup as _;

const RUNTIME: &str = "/api/v2/admin/agent-runtime";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "the agent runtime is the owner's, and with no agent program installed nothing updates",
            run: runtime,
        },
        Scenario {
            name: "agent programs follow the bundled recipes, and only the owner can approve a download or trust a registry",
            run: recipes,
        },
    ]
}

fn recipes(cx: &Context<'_>) -> anyhow::Result<()> {
    let cookie = cx.owner_cookie();
    let owner = As::Cookie(&cookie);
    let registry = format!("{RUNTIME}/recipe-registry");
    let downloads = format!("{RUNTIME}/claude/downloads");
    let wrong_terms = json!({"approved": true, "terms": "https://example.com/terms"});
    let view = cx.client.get(owner, RUNTIME)?.expect(200)?.json()?.clone();
    bundled_only(view.at("recipes"))?;
    let reply = cx.client.put(owner, &downloads, &wrong_terms)?;
    refused(&reply, 422, "recipe_setting_refused")?;
    let bad_registry = json!({"address": "https://example.com", "publicKeys": []});
    let reply = cx.client.put(owner, &registry, &bad_registry)?;
    refused(&reply, 422, "recipe_setting_refused")?;
    refused(
        &cx.client.put(owner, &downloads, &json!({"approved": true}))?,
        400,
        "invalid_approval",
    )?;
    refused(&cx.client.put(owner, &registry, &json!([]))?, 400, "invalid_registry")?;
    let unknown = format!("{RUNTIME}/no_such/downloads");
    refused(&cx.client.put(owner, &unknown, &wrong_terms)?, 404, "harness_not_found")?;
    let withdrawn = json!({"approved": false, "terms": ""});
    let kept = cx
        .client
        .put(owner, &downloads, &withdrawn)?
        .expect(200)?
        .json()?
        .clone();
    bundled_only(&kept)?;
    let forgotten = cx.client.delete(owner, &registry)?.expect(200)?.json()?.clone();
    bundled_only(&forgotten)?;
    let foreign = [("Origin", "https://elsewhere.example")];
    let reply = cx
        .client
        .send(Method::PUT, owner, &downloads, Some(&wrong_terms), &foreign)?;
    refused(&reply, 403, "untrusted_origin")?;
    for who in [cx.reader(), As::Nobody] {
        refused(&cx.client.put(who, &downloads, &wrong_terms)?, 403, "owner_required")?;
        refused(&cx.client.put(who, &registry, &bad_registry)?, 403, "owner_required")?;
        refused(&cx.client.delete(who, &registry)?, 403, "owner_required")?;
    }
    Ok(())
}

fn bundled_only(recipes: &Value) -> anyhow::Result<()> {
    ensure!(recipes.at("registry").is_null(), "no registry is built in: {recipes}");
    let programs = recipes.at("programs").as_array().cloned().unwrap_or_default();
    ensure!(programs.len() == 3, "every agent program has a recipe: {recipes}");
    for program in programs {
        ensure!(program.at("origin") == "bundled", "a bundled recipe: {program}");
        ensure!(
            *program.at("approved") == json!(false),
            "no vendor is approved: {program}"
        );
        ensure!(program.at("terms").is_string(), "the vendor's terms: {program}");
    }
    Ok(())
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
