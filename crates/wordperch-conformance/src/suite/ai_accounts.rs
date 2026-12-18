//! A reader's own AI accounts (#268, M8 slice 6): which providers they may connect and how each stands, the
//! provider's own sign-in, the QR handoff a TV makes and the same reader redeems, cancelling and signing out. Rust
//! answers them only with `WORDPERCH_RUST_INTELLIGENCE=on`.
//!
//! Only stand-ins: the owner turns on readers' OpenRouter through OpenCode in Admin, and the key a reader gives is
//! checked against `tests/integration/router.py`, never openrouter.ai. Claude and Codex aren't listed (they need the
//! agent runtime, which no comparison runs), so they are not found. Each key is synthetic and built from pieces.

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::annotations::{pair_tv, signed_out, untrusted};
use super::{Context, Scenario, refused, text};
use crate::client::{As, Payload};

const SETTINGS: &str = "/api/v2/admin/settings";
const MODEL: &str = "synthetic/lantern-small:free";
const BASE: &str = "/api/v2/me/ai";

/// A key the stand-in knows (`router.GOOD`), one it refuses (`router.REFUSED`), each built from pieces.
fn key(pair: &str) -> String {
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

fn owner_change(cx: &Context<'_>, on: bool) -> anyhow::Result<()> {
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
        off.json()?["connections"] == json!([]),
        "nothing is listed: {:?}",
        off.body
    );
    signed_out(cx, &Method::GET, BASE, None)?;
    owner_change(cx, true)?;
    let on = cx.client.get(cx.reader(), BASE)?.expect(200)?;
    let first = &on.json()?["connections"][0];
    ensure!(
        first["provider"] == "openrouter" && first["harness"] == "opencode",
        "{first}"
    );
    let tv = tv(cx)?;
    let seen = cx.client.get(As::Cookie(&tv), BASE)?.expect(200)?;
    ensure!(seen.json()?["signInHere"] == false, "a TV never signs in here");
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
    Ok(())
}

fn begin(cx: &Context<'_>) -> anyhow::Result<String> {
    let started = cx
        .client
        .post(cx.reader(), &format!("{BASE}/openrouter/sign-in"), &json!({}))?
        .expect(200)?;
    let body = started.json()?;
    ensure!(body["domain"] == "openrouter.ai", "{body}");
    text(body, "flow")
}

fn complete(cx: &Context<'_>, flow: &str, code: &str) -> anyhow::Result<crate::client::Reply> {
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
        403,
        "ai_sign_in_on_tv",
    )?;
    let flow = begin(cx)?;
    let at = format!("{path}/{flow}");
    let progress = cx.client.get(cx.reader(), &at)?.expect(200)?;
    ensure!(progress.json()?["state"] == "waiting", "{:?}", progress.body);
    // A code in the wrong shape never reaches OpenRouter and keeps the sign-in open.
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
    let large = json!({"code": "k".repeat(5000)});
    cx.client.post(cx.reader(), &at, &large)?.expect(413)?;
    // OpenRouter refuses the key: the sign-in ends.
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
    // Cancelling a sign-in: then it is gone.
    let flow = begin(cx)?;
    let at = format!("{path}/{flow}");
    untrusted(cx, Method::DELETE, &at, None)?;
    cx.client.delete(cx.reader(), &at)?.expect(204)?;
    let gone = cx.client.get(cx.reader(), &at)?.expect(200)?;
    ensure!(gone.json()?["state"] == "cancelled", "{:?}", gone.body);
    disconnect(cx)
}

fn disconnect(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = format!("{BASE}/openrouter");
    untrusted(cx, Method::DELETE, &path, None)?;
    signed_out(cx, &Method::DELETE, &path, None)?;
    let tv = tv(cx)?;
    refused(&cx.client.delete(As::Cookie(&tv), &path)?, 403, "ai_sign_in_on_tv")?;
    let removed = cx.client.delete(cx.reader(), &path)?.expect(200)?;
    ensure!(removed.json()?["provider"] == "openrouter", "{:?}", removed.body);
    let after = cx.client.get(cx.reader(), BASE)?.expect(200)?;
    let state: &Value = &after.json()?["connections"][0]["state"];
    ensure!(state == "signed_out", "{state}");
    refused(
        &cx.client.delete(cx.reader(), &format!("{BASE}/nobody"))?,
        404,
        "ai_provider_not_found",
    )?;
    Ok(())
}

fn redeem(cx: &Context<'_>, who: As<'_>, reference: &str) -> anyhow::Result<crate::client::Reply> {
    cx.client.post(
        who,
        &format!("{BASE}/openrouter/handoff/redeem"),
        &json!({"reference": reference}),
    )
}

fn handoff(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = format!("{BASE}/openrouter/handoff");
    untrusted(cx, Method::POST, &path, Some(&json!({})))?;
    signed_out(cx, &Method::POST, &path, Some(&json!({})))?;
    let tv = tv(cx)?;
    let made = cx.client.post(As::Cookie(&tv), &path, &json!({}))?.expect(200)?;
    let reference = text(made.json()?, "reference")?;
    // The TV never redeems; the reader's phone does, once.
    refused(&redeem(cx, As::Cookie(&tv), &reference)?, 403, "ai_sign_in_on_tv")?;
    let started = redeem(cx, cx.reader(), &reference)?.expect(200)?;
    ensure!(started.json()?["domain"] == "openrouter.ai", "{:?}", started.body);
    refused(&redeem(cx, cx.reader(), &reference)?, 404, "openrouter_handoff_invalid")?;
    refused(&redeem(cx, cx.reader(), "nothing")?, 404, "openrouter_handoff_invalid")?;
    let large = json!({"reference": "r".repeat(600)});
    cx.client
        .post(cx.reader(), &format!("{path}/redeem"), &large)?
        .expect(413)?;
    // At most three wait at once.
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
    ensure!(off.json()?["connections"] == json!([]), "{:?}", off.body);
    Ok(())
}
