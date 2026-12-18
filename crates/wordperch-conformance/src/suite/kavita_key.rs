//! The reader's Kavita key in their vault (#270, M10 slice S3d; Kotlin `VaultRoutes` with `Library.relinkKavita` and
//! `unlinkKavita`): a key replaced from Settings must belong to the Kavita account the reader signed in with, and
//! removing it signs the reader out everywhere.
//!
//! The second reader's key is removed, so they sign in again (through the owner's browser, as password sign-in may be
//! off) and the scenarios after these use their new session.

use anyhow::{Context as _, ensure};
use serde_json::json;

use super::vault::{LIST, credential};
use super::{Context, Scenario, cookie, refused, text};
use crate::client::As;

const KAVITA: &str = "/api/v2/me/credentials/library/kavita";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a Kavita key replaced from Settings must be the same account's",
            run: relink,
        },
        Scenario {
            name: "removing the Kavita key signs the reader out everywhere",
            run: unlink,
        },
    ]
}

fn relink(cx: &Context<'_>) -> anyhow::Result<()> {
    let reader = cx.descriptor.account("reader")?;
    let other = cx.descriptor.account("other")?;
    refused(
        &cx.client.put(cx.reader(), KAVITA, &json!({"secret": "short"}))?,
        422,
        "invalid_credential",
    )?;
    refused(
        &cx.client.put(cx.reader(), KAVITA, &json!({"secret": other.key}))?,
        409,
        "upstream_identity_changed",
    )?;
    let linked = cx
        .client
        .put(cx.reader(), KAVITA, &json!({"secret": format!(" {} ", reader.key)}))?
        .expect(200)?;
    ensure!(
        linked.json()?["provider"] == "kavita" && linked.json()?["state"] == "linked",
        "{}",
        linked.json()?
    );
    // A new link generation, and the same reader still signed in.
    cx.client.get(cx.reader(), "/api/v2/me")?.expect(200)?;
    Ok(())
}

fn unlink(cx: &Context<'_>) -> anyhow::Result<()> {
    let session = cx
        .state
        .get("other")
        .context("the admission scenario admitted no second reader")?;
    let list = cx.client.get(As::Cookie(&session), LIST)?.expect(200)?;
    let key = credential(list.json()?, "kavita").context("the second reader's Kavita key")?;
    let handle = text(key, "handle")?;
    cx.client
        .delete(As::Cookie(&session), &format!("{LIST}/{handle}"))?
        .expect(204)?;
    refused(
        &cx.client.get(As::Cookie(&session), "/api/v2/me")?,
        401,
        "sign_in_required",
    )?;
    let other = cx.descriptor.account("other")?;
    let owner = cx.owner_cookie();
    cx.pace("reader-sign-in", 1)?;
    let again = cx
        .client
        .post(As::Cookie(&owner), "/api/v2/auth/kavita", &json!({"key": other.key}))?
        .expect(200)?;
    let session = cookie(&again, "wordperch-reader")?;
    let list = cx.client.get(As::Cookie(&session), LIST)?.expect(200)?;
    ensure!(
        credential(list.json()?, "kavita").is_some_and(|k| k["state"] == "linked"),
        "{}",
        list.json()?
    );
    cx.state.set("other", session);
    Ok(())
}
