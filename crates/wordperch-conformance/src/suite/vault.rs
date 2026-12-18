//! Settings → AI keys: the reader's credential vault (#268, M8 slice 2). Keys are listed by slot, linked, replaced
//! and removed, as the reader and, for the list, their paired TV. A key's value never leaves the server again: not in
//! a reply or its headers, and not in plain text in any file of its state folder (Kotlin's `CredentialVaultTest`).
//!
//! `tests/integration/serve.py` seeds an `OpenAI` key that has expired (`settings_rows`); the reader's Kavita key is in
//! the vault already. The scenarios leave an OpenRouter key linked for the receipts (`suite::ai_settings`), which
//! remove it.

use std::path::Path;

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::annotations::{pair_tv, signed_out};
use super::{Context, Scenario, refused, text};
use crate::client::{As, NO_ORIGIN, Payload};

pub(super) const LIST: &str = "/api/v2/me/credentials";
pub(super) const OPENROUTER: &str = "/api/v2/me/credentials/intelligence/openrouter";
/// The stand-in OpenRouter's good key (`tests/integration/router.py`).
pub(super) const GOOD: &str = concat!(
    "sk-or-",
    "v1-5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e"
);
/// Keys only these scenarios link, to look for afterwards.
const FIRST: &str = concat!(
    "sk-or-",
    "v1-c0ffee00c0ffee11c0ffee22c0ffee33c0ffee44c0ffee55c0ffee66c0ffee77"
);
const SECOND: &str = concat!(
    "sk-or-",
    "v1-0ddba1100ddba1110ddba1120ddba1130ddba1140ddba1150ddba1160ddba117"
);
const MISSING: &str = "00000000-0000-4000-8000-000000000000";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "the vault lists a reader's keys by slot",
            run: listing,
        },
        Scenario {
            name: "a key is linked, replaced and removed",
            run: linking,
        },
        Scenario {
            name: "the vault refuses what it can't keep",
            run: refusals,
        },
        Scenario {
            name: "a key's value never leaves the server",
            run: no_leaks,
        },
    ]
}

/// The credential in `list` for `provider`.
pub(super) fn credential<'v>(list: &'v Value, provider: &str) -> Option<&'v Value> {
    list["credentials"]
        .as_array()?
        .iter()
        .find(|c| c["provider"] == provider)
}

fn listing(cx: &Context<'_>) -> anyhow::Result<()> {
    let list = cx.client.get(cx.reader(), LIST)?.expect(200)?;
    let openai = credential(list.json()?, "openai").context("the seeded OpenAI key")?;
    ensure!(openai["state"] == "expired", "{openai}");
    signed_out(cx, &Method::GET, LIST, None)?;
    refused(
        &cx.client.get(As::Cookie(&cx.owner_cookie()), LIST)?,
        401,
        "sign_in_required",
    )?;
    pair_tv(cx, cx.reader(), "vault-tv", "vault-tv-id")?;
    let tv = cx.state.get("vault-tv").context("no TV paired")?;
    let shown = cx
        .client
        .get(As::Cookie(&tv), "/api/v2/display/me/credentials")?
        .expect(200)?;
    ensure!(
        shown.json()? == list.json()?,
        "the TV sees another list: {:?}",
        shown.body
    );
    signed_out(cx, &Method::GET, "/api/v2/display/me/credentials", None)?;
    // A TV's cookie is not a reader's, nor the other way round.
    refused(&cx.client.get(As::Cookie(&tv), LIST)?, 401, "sign_in_required")?;
    refused(
        &cx.client.get(cx.reader(), "/api/v2/display/me/credentials")?,
        401,
        "sign_in_required",
    )?;
    let id = cx.state.get("vault-tv-id").context("no TV paired")?;
    cx.client
        .delete(cx.reader(), &format!("/api/v2/devices/{id}"))?
        .expect(204)?;
    Ok(())
}

fn linking(cx: &Context<'_>) -> anyhow::Result<()> {
    let linked = cx
        .client
        .put(cx.reader(), OPENROUTER, &json!({"secret": FIRST, "label": "Lab key"}))?
        .expect(200)?;
    let first = linked.json()?.clone();
    ensure!(first["state"] == "linked" && first["label"] == "Lab key", "{first}");
    // Spaces around a key are not part of it; the handle stays when the key is replaced.
    let replaced = cx
        .client
        .put(cx.reader(), OPENROUTER, &json!({"secret": format!("  {SECOND}\n")}))?
        .expect(200)?;
    ensure!(
        replaced.json()?["handle"] == first["handle"] && replaced.json()?["label"].is_null(),
        "{:?}",
        replaced.body
    );
    let handle = text(&first, "handle")?;
    let gone = format!("{LIST}/{handle}");
    cx.client.delete(cx.reader(), &gone)?.expect(204)?;
    refused(&cx.client.delete(cx.reader(), &gone)?, 404, "credential_not_found")?;
    let list = cx.client.get(cx.reader(), LIST)?.expect(200)?;
    ensure!(credential(list.json()?, "openrouter").is_none(), "{:?}", list.body);
    // The receipts read this one.
    cx.client
        .put(cx.reader(), OPENROUTER, &json!({"secret": GOOD, "label": "Stand-in"}))?
        .expect(200)?;
    Ok(())
}

fn refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    let body = json!({"secret": FIRST});
    refused(
        &cx.client
            .send(Method::PUT, cx.reader(), OPENROUTER, Some(&body), &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    signed_out(cx, &Method::PUT, OPENROUTER, Some(&body))?;
    refused(
        &cx.client.put(As::Cookie(&cx.owner_cookie()), OPENROUTER, &body)?,
        401,
        "sign_in_required",
    )?;
    for slot in [
        "intelligence/claude",
        "library/openrouter",
        "intelligence/codex",
        "other/thing",
    ] {
        refused(
            &cx.client.put(cx.reader(), &format!("{LIST}/{slot}"), &body)?,
            404,
            "credential_slot_not_found",
        )?;
    }
    for secret in ["short", "  seven  ", ""] {
        refused(
            &cx.client.put(cx.reader(), OPENROUTER, &json!({"secret": secret}))?,
            422,
            "invalid_credential",
        )?;
    }
    let long = "k".repeat(9000);
    let too_long = cx.client.put(cx.reader(), OPENROUTER, &json!({"secret": long}))?;
    ensure!(too_long.status >= 400, "a 9000-character key: {}", too_long.status);
    for odd in [
        json!({"secret": FIRST, "extra": 1}),
        json!({"label": "No key"}),
        json!([]),
    ] {
        let reply = cx.client.put(cx.reader(), OPENROUTER, &odd)?;
        ensure!(reply.status >= 400, "{odd}: {}", reply.status);
    }
    let form = cx.client.send_payload(
        Method::PUT,
        cx.reader(),
        OPENROUTER,
        Payload::Raw("text/plain", FIRST.as_bytes()),
        &[],
    )?;
    ensure!(form.status >= 400, "a plain-text key: {}", form.status);
    let gone = format!("{LIST}/{MISSING}");
    refused(
        &cx.client.send(Method::DELETE, cx.reader(), &gone, None, &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    signed_out(cx, &Method::DELETE, &gone, None)?;
    refused(&cx.client.delete(cx.reader(), &gone)?, 404, "credential_not_found")?;
    let long = format!("{LIST}/{}", "h".repeat(65));
    refused(&cx.client.delete(cx.reader(), &long)?, 404, "credential_not_found")?;
    Ok(())
}

/// Every file under `folder`, read whole.
fn files(folder: &Path, out: &mut Vec<(String, Vec<u8>)>) -> anyhow::Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            files(&path, out)?;
        } else if let Ok(bytes) = std::fs::read(&path) {
            out.push((path.display().to_string(), bytes));
        }
    }
    Ok(())
}

fn holds(haystack: &[u8], needle: &str) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle.as_bytes())
}

/// No reply of these scenarios and no file of the server's state holds a key linked here, whole or in part.
fn no_leaks(cx: &Context<'_>) -> anyhow::Result<()> {
    let readers = cx
        .client
        .get(As::Cookie(&cx.owner_cookie()), "/api/v2/admin/readers")?
        .expect(200)?;
    let list = cx.client.get(cx.reader(), LIST)?.expect(200)?;
    let handle = text(credential(list.json()?, "openrouter").context("no key")?, "handle")?;
    ensure!(
        !readers.json()?.to_string().contains(&handle),
        "the owner sees a handle"
    );
    let needles: Vec<&str> = [FIRST, SECOND, GOOD]
        .iter()
        .flat_map(|key| [*key, &key[19..43]])
        .collect();
    for exchange in cx.client.exchanges() {
        let seen = format!("{:?} {:?} {}", exchange.body, exchange.headers, exchange.target);
        for needle in &needles {
            ensure!(
                !seen.contains(needle),
                "{} {} shows a key",
                exchange.method,
                exchange.target
            );
        }
    }
    // The state folder: the database, its log and every other file the server keeps.
    let state = cx
        .server
        .database
        .parent()
        .and_then(Path::parent)
        .context("the server's state folder")?;
    let mut all = Vec::new();
    files(state, &mut all)?;
    for (path, bytes) in &all {
        for needle in &needles {
            ensure!(!holds(bytes, needle), "{path} holds a key");
        }
    }
    Ok(())
}
