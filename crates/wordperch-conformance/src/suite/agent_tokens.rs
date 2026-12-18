//! Settings → AI agents: a reader's MCP tokens (#268, M8 slice 2), listed with what each did, made, allowed to make
//! changes and revoked. Making a token or letting one change things needs the Intelligence permission.
//!
//! `tests/integration/serve.py` seeds nine active tokens (`settings_rows`), one short of the most a reader may hold,
//! the first with a change and a quoted passage in its log, and a revoked one (`ai_rows`). The last scenario leaves
//! only the first seeded token active, so `suite::mcp` can make its own. Tokens made in the same
//! second list in their random IDs' order, so each new one waits for a second of its own.

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::annotations::signed_out;
use super::settings::next_second;
use super::{Context, Scenario, refused, text};
use crate::client::{As, NO_ORIGIN, Payload};

const AGENTS: &str = "/api/v2/me/agents";
const MISSING: &str = "00000000-0000-4000-8000-000000000000";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "agent tokens are listed with what they did",
            run: listing,
        },
        Scenario {
            name: "agent tokens are made, changed and revoked",
            run: lifecycle,
        },
        Scenario {
            name: "agent tokens refuse what they can't take",
            run: refusals,
        },
        Scenario {
            name: "agent tokens need Intelligence to make or change",
            run: permission,
        },
    ]
}

fn listed(cx: &Context<'_>) -> anyhow::Result<Value> {
    Ok(cx.client.get(cx.reader(), AGENTS)?.expect(200)?.json()?.clone())
}

fn listing(cx: &Context<'_>) -> anyhow::Result<()> {
    let list = listed(cx)?;
    let tokens = list["tokens"].as_array().context("no tokens")?;
    ensure!(tokens.len() == 10, "{list}");
    let first = &tokens[0];
    ensure!(
        first["label"] == "Seeded helper 9" && tokens[9]["revokedAt"].is_number(),
        "active tokens first, newest first: {list}"
    );
    let helper = tokens
        .iter()
        .find(|t| t["label"] == "Seeded helper 1")
        .context("the first seeded token")?;
    ensure!(
        helper["changes"] == 1 && helper["recent"].as_array().is_some_and(|r| r.len() == 2),
        "{helper}"
    );
    signed_out(cx, &Method::GET, AGENTS, None)?;
    refused(
        &cx.client.get(As::Cookie(&cx.owner_cookie()), AGENTS)?,
        401,
        "sign_in_required",
    )?;
    Ok(())
}

fn create(cx: &Context<'_>, body: &Value) -> anyhow::Result<crate::client::Reply> {
    cx.client.post(cx.reader(), AGENTS, body)
}

fn lifecycle(cx: &Context<'_>) -> anyhow::Result<()> {
    next_second();
    let made = create(cx, &json!({"label": "  Desk agent  ", "allowChanges": true}))?.expect(201)?;
    let body = made.json()?;
    let secret = text(body, "secret")?;
    ensure!(secret.starts_with("wpa_"), "{body}");
    let token = &body["token"];
    ensure!(
        token["label"] == "Desk agent" && token["allowChanges"] == true && token["hint"] == secret[secret.len() - 4..],
        "{body}"
    );
    let id = text(token, "id")?;
    // The tenth active token is the last.
    refused(&create(cx, &json!({"label": "Eleventh"}))?, 429, "agent_token_limit")?;
    let path = format!("{AGENTS}/{id}");
    let off = cx
        .client
        .send(
            Method::PATCH,
            cx.reader(),
            &path,
            Some(&json!({"allowChanges": false})),
            &[],
        )?
        .expect(200)?;
    ensure!(off.json()?["allowChanges"] == false, "{:?}", off.body);
    ensure!(listed(cx)?["tokens"][0]["id"] == id, "the newest token is first");
    cx.client.delete(cx.reader(), &path)?.expect(204)?;
    cx.client.delete(cx.reader(), &path)?.expect(204)?;
    // A revoked token keeps its place among the revoked and can't be changed.
    let patched = cx.client.send(
        Method::PATCH,
        cx.reader(),
        &path,
        Some(&json!({"allowChanges": true})),
        &[],
    )?;
    ensure!(matches!(patched.status, 200 | 404 | 409), "{}", patched.status);
    next_second();
    let again = create(cx, &json!({"label": "Reading agent"}))?.expect(201)?;
    ensure!(again.json()?["token"]["allowChanges"] == false, "{:?}", again.body);
    let again = text(&again.json()?["token"], "id")?;
    cx.client
        .delete(cx.reader(), &format!("{AGENTS}/{again}"))?
        .expect(204)?;
    let list = listed(cx)?;
    ensure!(list["tokens"].as_array().is_some_and(|t| t.len() == 12), "{list}");
    Ok(())
}

fn refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    for label in ["", "   ", "l".repeat(61).as_str(), "Tab\there", "Bell\u{7}"] {
        refused(&create(cx, &json!({"label": label}))?, 422, "invalid_agent_token")?;
    }
    for odd in [
        json!({}),
        json!({"label": "A", "extra": 1}),
        json!({"label": 3}),
        json!([]),
    ] {
        let reply = create(cx, &odd)?;
        ensure!(reply.status >= 400, "{odd}: {}", reply.status);
    }
    let long = json!({"label": "x".repeat(2000)});
    ensure!(create(cx, &long)?.status >= 400, "a 2000-character label");
    let plain = cx.client.send_payload(
        Method::POST,
        cx.reader(),
        AGENTS,
        Payload::Raw("text/plain", b"{\"label\":\"A\"}"),
        &[],
    )?;
    ensure!(plain.status >= 400, "a plain-text body: {}", plain.status);
    let body = json!({"label": "Elsewhere"});
    refused(
        &cx.client
            .send(Method::POST, cx.reader(), AGENTS, Some(&body), &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    signed_out(cx, &Method::POST, AGENTS, Some(&body))?;
    let change = json!({"allowChanges": true});
    for id in [MISSING.to_owned(), "t".repeat(65)] {
        let path = format!("{AGENTS}/{id}");
        refused(
            &cx.client.send(Method::PATCH, cx.reader(), &path, Some(&change), &[])?,
            404,
            "agent_token_not_found",
        )?;
        refused(&cx.client.delete(cx.reader(), &path)?, 404, "agent_token_not_found")?;
    }
    let seeded = format!("{AGENTS}/5eed8000-0000-4000-8000-000000000032");
    for (method, sent) in [(Method::PATCH, Some(&change)), (Method::DELETE, None)] {
        refused(
            &cx.client
                .send(method.clone(), cx.reader(), &seeded, sent, &[NO_ORIGIN])?,
            403,
            "untrusted_origin",
        )?;
        signed_out(cx, &method, &seeded, sent)?;
    }
    for odd in [
        json!({}),
        json!({"allowChanges": "yes"}),
        json!({"allowChanges": true, "x": 1}),
    ] {
        let reply = cx.client.send(Method::PATCH, cx.reader(), &seeded, Some(&odd), &[])?;
        ensure!(reply.status >= 400, "{odd}: {}", reply.status);
    }
    Ok(())
}

fn permission(cx: &Context<'_>) -> anyhow::Result<()> {
    let me = cx.client.get(cx.reader(), "/api/v2/me")?.expect(200)?;
    let page = format!("/api/v2/admin/readers/{}/permissions", text(me.json()?, "id")?);
    let owner = cx.owner_cookie();
    let off = json!({"libraries": null, "download": true, "upload": true, "metadata": true, "intelligence": false,
        "dailyRequests": null, "monthlyRequests": null});
    cx.client.put(As::Cookie(&owner), &page, &off)?.expect(200)?;
    let seeded = format!("{AGENTS}/5eed8000-0000-4000-8000-000000000039");
    let refusals = (|| {
        let body = json!({"label": "Denied"});
        refused(&create(cx, &body)?, 403, "permission_denied")?;
        let cross = cx
            .client
            .send(Method::POST, cx.reader(), AGENTS, Some(&body), &[NO_ORIGIN])?;
        refused(&cross, 403, "permission_denied")?;
        let change = json!({"allowChanges": true});
        refused(
            &cx.client
                .send(Method::PATCH, cx.reader(), &seeded, Some(&change), &[])?,
            403,
            "permission_denied",
        )?;
        refused(&create(cx, &json!({"label": ""}))?, 403, "permission_denied")?;
        // Listing and revoking need none.
        listed(cx)?;
        cx.client.delete(cx.reader(), &seeded)?.expect(204)?;
        Ok::<_, anyhow::Error>(())
    })();
    cx.client.delete(As::Cookie(&owner), &page)?.expect(200)?;
    refusals?;
    // Only the first seeded token stays active, leaving room for the tokens `suite::mcp` makes.
    for n in 32..=38 {
        cx.client
            .delete(cx.reader(), &format!("{AGENTS}/5eed8000-0000-4000-8000-0000000000{n}"))?
            .expect(204)?;
    }
    Ok(())
}
