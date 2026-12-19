use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::{Context, Scenario, refused, text};
use crate::client::{As, NO_ORIGIN, Reply};
use crate::json::Lookup as _;

const ADMIN: &str = "/api/v2/admin/keys";
const MINE: &str = "/api/v2/me/keys";

const KEY_LIMIT: usize = 20;

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "the owner's API keys",
            run: admin_keys,
        },
        Scenario {
            name: "the owner's keys are limited",
            run: admin_limit,
        },
        Scenario {
            name: "a reader's API keys",
            run: reader_keys,
        },
    ]
}

fn created(reply: &Reply) -> anyhow::Result<(String, String)> {
    let body = reply.json()?;
    let secret = text(body, "secret")?;
    ensure!(
        secret.starts_with("wpk_") && secret.len() == 47,
        "a key isn't wpk_ and 43 characters"
    );
    let id = body
        .at("key")
        .at("id")
        .as_str()
        .context("the new key has no id")?
        .to_owned();
    ensure!(
        *body.at("key").at("hint") == Value::String(secret[secret.len() - 4..].to_owned()),
        "the hint isn't the key's last four characters"
    );
    Ok((id, secret))
}

fn logged(cx: &Context<'_>, who: As<'_>, list: &str, uses: u64) -> anyhow::Result<()> {
    cx.client.wait_for(who, list, 10, |r| {
        r.body
            .as_ref()
            .is_some_and(|b| b.at("keys").at(0).at("uses").as_u64() == Some(uses))
    })
}

fn admin_keys(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    let owner = As::Cookie(&owner);
    let list = cx.client.get(owner, ADMIN)?.expect(200)?;
    ensure!(
        list.json()?.at("keys").as_array().is_some_and(Vec::is_empty),
        "the owner already has keys: {}",
        list.json()?
    );
    refused(&cx.client.get(cx.reader(), ADMIN)?, 403, "owner_required")?;
    let script = json!({"label": "Nightly report", "scopes": ["admin"]});
    refused(
        &cx.client
            .send(Method::POST, owner, ADMIN, Some(&script), &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    refused(&cx.client.post(cx.reader(), ADMIN, &script)?, 403, "owner_required")?;
    for bad in [
        json!({"label": "", "scopes": ["admin"]}),
        json!({"label": "x".repeat(61), "scopes": ["admin"]}),
        json!({"label": "Reader scope", "scopes": ["library:read"]}),
        json!({"label": "No scope", "scopes": []}),
        json!({"label": "Libraries", "scopes": ["admin"], "libraries": ["1"]}),
        json!({"label": "Forever and a day", "scopes": ["admin"], "expiresInDays": 0}),
    ] {
        refused(&cx.client.post(owner, ADMIN, &bad)?, 422, "invalid_api_key")?;
    }
    let (id, secret) = created(&cx.client.post(owner, ADMIN, &script)?.expect(201)?)?;
    let list = cx.client.get(owner, ADMIN)?.expect(200)?;
    ensure!(
        list.json()?.at("keys").as_array().is_some_and(|k| k.len() == 1),
        "one key expected: {}",
        list.json()?
    );
    let key = As::Bearer(&secret);
    cx.client.get(key, "/api/v2/admin/readers")?.expect(200)?;
    logged(cx, owner, ADMIN, 1)?;
    refused(&cx.client.get(key, ADMIN)?, 403, "api_key_scope")?;
    logged(cx, owner, ADMIN, 2)?;
    refused(&cx.client.post(key, ADMIN, &script)?, 403, "api_key_scope")?;
    logged(cx, owner, ADMIN, 3)?;
    refused(&cx.client.delete(key, &format!("{ADMIN}/{id}"))?, 403, "api_key_scope")?;
    logged(cx, owner, ADMIN, 4)?;
    let list = cx.client.get(owner, ADMIN)?.expect(200)?;
    ensure!(
        list.json()?.at("keys").at(0).at("uses").as_u64() == Some(4),
        "four uses expected: {}",
        list.json()?
    );
    let path = format!("{ADMIN}/{id}");
    refused(
        &cx.client.send(Method::DELETE, owner, &path, None, &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    cx.client.delete(owner, &path)?.expect(204)?;
    refused(&cx.client.get(key, "/api/v2/admin/readers")?, 401, "api_key_invalid")?;
    cx.client.delete(owner, &path)?.expect(204)?;
    refused(
        &cx.client
            .delete(owner, &format!("{ADMIN}/00000000-0000-0000-0000-000000000000"))?,
        404,
        "api_key_not_found",
    )?;
    refused(
        &cx.client.delete(owner, &format!("{ADMIN}/{}", "x".repeat(65)))?,
        404,
        "api_key_not_found",
    )?;
    let list = cx.client.get(owner, ADMIN)?.expect(200)?;
    ensure!(
        list.json()?.at("keys").at(0).at("revokedAt").is_number(),
        "the key isn't revoked: {}",
        list.json()?
    );
    Ok(())
}

fn admin_limit(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    let owner = As::Cookie(&owner);
    let mut made = Vec::new();
    for n in 1..=KEY_LIMIT {
        let reply = cx
            .client
            .post(
                owner,
                ADMIN,
                &json!({"label": format!("Batch {n:02}"), "scopes": ["admin"]}),
            )?
            .expect(201)?;
        made.push(created(&reply)?.0);
    }
    let over = cx
        .client
        .post(owner, ADMIN, &json!({"label": "One too many", "scopes": ["admin"]}))?;
    refused(&over, 429, "api_key_limit")?;
    let first = made.first().context("no key was made")?;
    cx.client.delete(owner, &format!("{ADMIN}/{first}"))?.expect(204)?;
    cx.client
        .post(owner, ADMIN, &json!({"label": "Replacement", "scopes": ["admin"]}))?
        .expect(201)?;
    Ok(())
}

fn reader_keys(cx: &Context<'_>) -> anyhow::Result<()> {
    let script = json!({"label": "Reading log", "scopes": ["library:read", "progress:read"], "expiresInDays": 30});
    refused(&cx.client.post(As::Nobody, MINE, &script)?, 401, "sign_in_required")?;
    refused(
        &cx.client
            .post(cx.reader(), MINE, &json!({"label": "Admin", "scopes": ["admin"]}))?,
        422,
        "invalid_api_key",
    )?;
    let (id, secret) = created(&cx.client.post(cx.reader(), MINE, &script)?.expect(201)?)?;
    let list = cx.client.get(cx.reader(), MINE)?.expect(200)?;
    ensure!(
        list.json()?.at("keys").as_array().is_some_and(|k| k.len() == 1),
        "one key expected: {}",
        list.json()?
    );
    let key = As::Bearer(&secret);
    cx.client.get(key, "/api/v2/books")?.expect(200)?;
    logged(cx, cx.reader(), MINE, 1)?;
    refused(&cx.client.get(key, "/api/v2/highlights")?, 403, "api_key_scope")?;
    logged(cx, cx.reader(), MINE, 2)?;
    let path = format!("{MINE}/{id}");
    refused(
        &cx.client.send(Method::DELETE, cx.reader(), &path, None, &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    if let Some(other) = cx.state.get("other") {
        refused(&cx.client.delete(As::Cookie(&other), &path)?, 404, "api_key_not_found")?;
    }
    cx.client.delete(cx.reader(), &path)?.expect(204)?;
    refused(&cx.client.get(key, "/api/v2/books")?, 401, "api_key_invalid")?;
    refused(
        &cx.client
            .delete(cx.reader(), &format!("{MINE}/00000000-0000-0000-0000-000000000000"))?,
        404,
        "api_key_not_found",
    )?;
    Ok(())
}
