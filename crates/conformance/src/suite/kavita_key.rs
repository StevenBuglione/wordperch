use anyhow::{Context as _, ensure};
use serde_json::json;

use super::vault::{LIST, credential};
use super::{Context, Scenario, refused, text};
use crate::client::As;
use crate::json::Lookup as _;

const KAVITA: &str = "/api/v2/me/credentials/library/kavita";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a Kavita key replaced from Settings must be the same account's",
            run: relink,
        },
        Scenario {
            name: "removing the Kavita key keeps the reader signed in",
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
        linked.json()?.at("provider") == "kavita" && linked.json()?.at("state") == "linked",
        "{}",
        linked.json()?
    );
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
    let me = cx.client.get(As::Cookie(&session), "/api/v2/me")?.expect(200)?;
    ensure!(
        me.json()?.at("libraryAvailable") == false,
        "the library stayed: {}",
        me.json()?
    );
    refused(
        &cx.client.get(As::Cookie(&session), "/api/v2/books")?,
        401,
        "sign_in_required",
    )?;
    let other = cx.descriptor.account("other")?;
    for wrong in [
        json!({"secret": "not the password", "username": other.username}),
        json!({"secret": "", "username": other.username}),
    ] {
        refused(
            &cx.client.put(As::Cookie(&session), KAVITA, &wrong)?,
            422,
            "invalid_credential",
        )?;
    }
    refused(
        &cx.client.put(
            As::Cookie(&session),
            KAVITA,
            &json!({"secret": cx.descriptor.account("reader")?.key}),
        )?,
        409,
        "library_account_in_use",
    )?;
    cx.client.get(As::Cookie(&session), "/api/v2/me")?.expect(200)?;
    cx.client
        .put(
            As::Cookie(&session),
            KAVITA,
            &json!({"secret": other.password, "username": other.username}),
        )?
        .expect(200)?;
    let list = cx.client.get(As::Cookie(&session), LIST)?.expect(200)?;
    ensure!(
        credential(list.json()?, "kavita").is_some_and(|k| k.at("state") == "linked"),
        "{}",
        list.json()?
    );
    Ok(())
}
