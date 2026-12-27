use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::annotations::{pair_tv, signed_out, untrusted};
use super::{Context, Scenario, refused, text};
use crate::client::{As, Payload};
use crate::json::Lookup as _;

const SETTINGS: &str = "/api/v2/admin/settings";
const MODEL: &str = "synthetic/lantern-small:free";
const BASE: &str = "/api/v2/me/ai";

pub(super) fn key(pair: &str) -> String {
    format!("sk-or-v1-{}", pair.repeat(32))
}

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a reader's AI accounts are listed for them and their TV",
            run: listed,
        },
        Scenario {
            name: "a reader connects their OpenRouter key and signs out",
            run: sign_in,
        },
        Scenario {
            name: "a TV hands a sign-in to the reader's phone",
            run: handoff,
        },
    ]
}

pub(super) fn owner_change(cx: &Context<'_>, on: bool) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    cx.client
        .put(
            As::Cookie(&owner),
            SETTINGS,
            &json!({"readerOpenCode": {"on": on, "freeModel": MODEL}}),
        )?
        .expect(200)?;
    Ok(())
}

fn tv(cx: &Context<'_>) -> anyhow::Result<String> {
    if cx.state.get("accounts-tv").is_none() {
        pair_tv(cx, cx.reader(), "accounts-tv", "accounts-tv-id")?;
    }
    cx.state.get("accounts-tv").context("no TV paired")
}

fn listed(cx: &Context<'_>) -> anyhow::Result<()> {
    let off = cx.client.get(cx.reader(), BASE)?.expect(200)?;
    ensure!(
        *off.json()?.at("connections") == json!([]),
        "nothing is listed: {:?}",
        off.body
    );
    signed_out(cx, &Method::GET, BASE, None)?;
    owner_change(cx, true)?;
    let on = cx.client.get(cx.reader(), BASE)?.expect(200)?;
    let first = on.json()?.at("connections").at(0);
    ensure!(
        first.at("provider") == "openrouter" && first.at("harness") == "opencode",
        "{first}"
    );
    let tv = tv(cx)?;
    let seen = cx.client.get(As::Cookie(&tv), BASE)?.expect(200)?;
    ensure!(seen.json()?.at("signInHere") == false, "a TV never signs in here");
    for path in [
        format!("{BASE}/nobody/sign-in"),
        format!("{BASE}/claude/sign-in"),
        format!("{BASE}/codex/sign-in"),
    ] {
        refused(
            &cx.client.post(cx.reader(), &path, &json!({}))?,
            404,
            "ai_provider_not_found",
        )?;
    }
    let agreed = json!({"version": "synthetic"});
    refused(
        &cx.client
            .post(cx.reader(), &format!("{BASE}/nobody/agreement"), &agreed)?,
        404,
        "ai_provider_not_found",
    )?;
    let agreement = format!("{BASE}/openrouter/agreement");
    signed_out(cx, &Method::POST, &agreement, Some(&agreed))?;
    ensure!(
        *first.at("disclosure") == Value::Null,
        "nothing to agree to here: {first}"
    );
    cx.client.post(cx.reader(), &agreement, &agreed)?.expect(204)?;
    Ok(())
}

pub(super) fn begin(cx: &Context<'_>) -> anyhow::Result<String> {
    let started = cx
        .client
        .post(cx.reader(), &format!("{BASE}/openrouter/sign-in"), &json!({}))?
        .expect(200)?;
    let body = started.json()?;
    ensure!(body.at("domain") == "openrouter.ai", "{body}");
    text(body, "flow")
}

pub(super) fn complete(cx: &Context<'_>, flow: &str, code: &str) -> anyhow::Result<crate::client::Reply> {
    cx.client.post(
        cx.reader(),
        &format!("{BASE}/openrouter/sign-in/{flow}"),
        &json!({"code": code}),
    )
}

fn sign_in(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = format!("{BASE}/openrouter/sign-in");
    untrusted(cx, Method::POST, &path, Some(&json!({})))?;
    signed_out(cx, &Method::POST, &path, Some(&json!({})))?;
    let tv = tv(cx)?;
    refused(
        &cx.client.post(As::Cookie(&tv), &path, &json!({}))?,
        401,
        "sign_in_required",
    )?;
    let flow = begin(cx)?;
    let at = format!("{path}/{flow}");
    let progress = cx.client.get(cx.reader(), &at)?.expect(200)?;
    ensure!(progress.json()?.at("state") == "waiting", "{:?}", progress.body);
    refused(
        &complete(cx, &flow, "not-a-key")?,
        422,
        "openrouter_sign_in_code_format",
    )?;
    refused(&complete(cx, "short", "x")?, 404, "openrouter_sign_in_invalid")?;
    refused(&complete(cx, &"f".repeat(129), "x")?, 404, "openrouter_sign_in_invalid")?;
    cx.client
        .send_payload(Method::POST, cx.reader(), &at, Payload::Raw("text/plain", b"{}"), &[])?
        .expect(415)?;
    refused(&complete(cx, &flow, &key("0d"))?, 422, "openrouter_sign_in_failed")?;
    refused(&complete(cx, &flow, &key("5e"))?, 404, "openrouter_sign_in_invalid")?;
    let flow = begin(cx)?;
    let done = complete(cx, &flow, &key("5e"))?.expect(200)?;
    ensure!(
        done.json()? == &json!({"provider": "openrouter", "state": "connected"}),
        "{:?}",
        done.body
    );
    ensure!(!done.json()?.to_string().contains("sk-or-"), "a key is never echoed");
    refused(&complete(cx, &flow, &key("5e"))?, 404, "openrouter_sign_in_invalid")?;
    let list = cx.client.get(cx.reader(), BASE)?.expect(200)?;
    ensure!(!list.json()?.to_string().contains("sk-or-"), "a key is never listed");
    let flow = begin(cx)?;
    let at = format!("{path}/{flow}");
    untrusted(cx, Method::DELETE, &at, None)?;
    cx.client.delete(cx.reader(), &at)?.expect(204)?;
    let gone = cx.client.get(cx.reader(), &at)?.expect(200)?;
    ensure!(gone.json()?.at("state") == "cancelled", "{:?}", gone.body);
    disconnect(cx)
}

fn disconnect(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = format!("{BASE}/openrouter");
    untrusted(cx, Method::DELETE, &path, None)?;
    signed_out(cx, &Method::DELETE, &path, None)?;
    let tv = tv(cx)?;
    refused(&cx.client.delete(As::Cookie(&tv), &path)?, 401, "sign_in_required")?;
    latest(cx, &tv, "signed_in")?;
    let removed = cx.client.delete(cx.reader(), &path)?.expect(200)?;
    let left = removed.json()?;
    ensure!(left.at("provider") == "openrouter", "{:?}", removed.body);
    ensure!(
        left.at("removed") == true && left.at("access") == "open",
        "{:?}",
        removed.body
    );
    latest(cx, &tv, "signed_out")?;
    let again = cx.client.delete(cx.reader(), &path)?.expect(200)?;
    ensure!(again.json()?.at("access").is_null(), "{:?}", again.body);
    let after = cx.client.get(cx.reader(), BASE)?.expect(200)?;
    let state: &Value = after.json()?.at("connections").at(0).at("state");
    ensure!(state == "signed_out", "{state}");
    let manage: &Value = after.json()?.at("connections").at(0).at("manage");
    ensure!(manage == "https://openrouter.ai/settings/keys", "{manage}");
    let unresolved: &Value = after.json()?.at("unresolved");
    ensure!(unresolved == &serde_json::json!([]), "{unresolved}");
    settle(cx, &format!("{path}/unresolved"))?;
    refused(
        &cx.client.delete(cx.reader(), &format!("{BASE}/nobody"))?,
        404,
        "ai_provider_not_found",
    )?;
    Ok(())
}

fn latest(cx: &Context<'_>, tv: &str, what: &str) -> anyhow::Result<()> {
    let mine = cx.client.get(cx.reader(), BASE)?.expect(200)?;
    let events: &Value = mine.json()?.at("connections").at(0).at("history");
    ensure!(events.at(0).at("what") == what, "{events}");
    let shown = cx.client.get(As::Cookie(tv), BASE)?.expect(200)?;
    let events: &Value = shown.json()?.at("connections").at(0).at("history");
    ensure!(events == &json!([]), "a TV shows no history: {events}");
    Ok(())
}

fn settle(cx: &Context<'_>, path: &str) -> anyhow::Result<()> {
    untrusted(cx, Method::DELETE, path, None)?;
    signed_out(cx, &Method::DELETE, path, None)?;
    let tv = tv(cx)?;
    refused(&cx.client.delete(As::Cookie(&tv), path)?, 401, "sign_in_required")?;
    cx.client.delete(cx.reader(), path)?.expect(204)?;
    Ok(())
}

fn redeem(cx: &Context<'_>, who: As<'_>, reference: &str) -> anyhow::Result<crate::client::Reply> {
    cx.client.post(
        who,
        &format!("{BASE}/openrouter/handoff/redeem"),
        &json!({"reference": reference}),
    )
}

fn going(cx: &Context<'_>, tv: &str, reference: &str, state: &str) -> anyhow::Result<()> {
    let path = format!("{BASE}/openrouter/handoff/progress");
    let said = cx
        .client
        .post(As::Cookie(tv), &path, &json!({"reference": reference}))?
        .expect(200)?;
    ensure!(*said.json()?.at("state") == json!(state), "{:?}", said.body);
    Ok(())
}

fn handoff(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = format!("{BASE}/openrouter/handoff");
    untrusted(cx, Method::POST, &path, Some(&json!({})))?;
    signed_out(cx, &Method::POST, &path, Some(&json!({})))?;
    let tv = tv(cx)?;
    let made = cx.client.post(As::Cookie(&tv), &path, &json!({}))?.expect(200)?;
    let reference = text(made.json()?, "reference")?;
    refused(&redeem(cx, As::Cookie(&tv), &reference)?, 401, "sign_in_required")?;
    let asked = format!("{path}/progress");
    untrusted(cx, Method::POST, &asked, Some(&json!({"reference": reference})))?;
    signed_out(cx, &Method::POST, &asked, Some(&json!({"reference": reference})))?;
    going(cx, &tv, &reference, "waiting")?;
    let started = redeem(cx, cx.reader(), &reference)?.expect(200)?;
    ensure!(started.json()?.at("domain") == "openrouter.ai", "{:?}", started.body);
    going(cx, &tv, &reference, "waiting")?;
    let flow = text(started.json()?, "flow")?;
    let ended = format!("{BASE}/openrouter/sign-in/{flow}");
    cx.client.delete(cx.reader(), &ended)?.expect(204)?;
    going(cx, &tv, &reference, "cancelled")?;
    going(cx, &tv, "nothing", "expired")?;
    refused(&redeem(cx, cx.reader(), &reference)?, 404, "openrouter_handoff_invalid")?;
    refused(&redeem(cx, cx.reader(), "nothing")?, 404, "openrouter_handoff_invalid")?;
    let made = cx.client.post(As::Cookie(&tv), &path, &json!({}))?.expect(200)?;
    let reference = text(made.json()?, "reference")?;
    let started = redeem(cx, cx.reader(), &reference)?.expect(200)?;
    let flow = text(started.json()?, "flow")?;
    complete(cx, &flow, &key("5e"))?.expect(200)?;
    going(cx, &tv, &reference, "connected")?;
    cx.client
        .delete(cx.reader(), &format!("{BASE}/openrouter"))?
        .expect(200)?;
    for _ in 0..3 {
        cx.client.post(cx.reader(), &path, &json!({}))?.expect(200)?;
    }
    refused(
        &cx.client.post(cx.reader(), &path, &json!({}))?,
        429,
        "openrouter_sign_in_busy",
    )?;
    owner_change(cx, false)?;
    let off = cx.client.get(cx.reader(), BASE)?.expect(200)?;
    ensure!(*off.json()?.at("connections") == json!([]), "{:?}", off.body);
    Ok(())
}
