use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::plugins::{ADMIN, VIEW_LAB, VIEWS, install, owner, remove};
use super::settings::{next_second, send};
use super::{Context, Scenario, nth, refused, text};
use crate::client::{As, Reply};
use crate::json::Lookup as _;

const OWNER_KEYS: &str = "/api/v2/admin/keys";
const READER_KEYS: &str = "/api/v2/me/keys";
const AUTOMATIONS: &str = "/api/v2/me/automations";
const HELLO: &str = "/api/v2/plugins/fixture.greeter/api/hello/Ada";
const HOOKS: &str = "fixture.hooks";
const KEY_LIMIT: usize = 20;

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a plugin route checks scripts' keys",
            run: bearer_keys,
        },
        Scenario {
            name: "a plugin route takes a reader's key in their cookie",
            run: cookie_key,
        },
        Scenario {
            name: "a plugin's views and suggestions open a borrowed book",
            run: borrowed,
        },
        Scenario {
            name: "a plugin's hook takes a reader's automation",
            run: hooked,
        },
    ]
}

fn created(reply: &Reply) -> anyhow::Result<(String, String)> {
    let body = reply.json()?;
    let id = body
        .at("key")
        .at("id")
        .as_str()
        .context("the new key has no id")?
        .to_owned();
    Ok((id, text(body, "secret")?))
}

fn logged(cx: &Context<'_>, who: As<'_>, list: &str, uses: u64) -> anyhow::Result<()> {
    cx.client.wait_for(who, list, 10, |r| {
        r.body
            .as_ref()
            .is_some_and(|b| b.at("keys").at(0).at("uses").as_u64() == Some(uses))
    })
}

fn room(cx: &Context<'_>, owner: As<'_>) -> anyhow::Result<()> {
    let list = cx.client.unrecorded()?.get(owner, OWNER_KEYS)?.expect(200)?;
    let mut live: Vec<(&str, &str)> = list
        .json()?
        .at("keys")
        .as_array()
        .context("no keys")?
        .iter()
        .filter(|k| k.at("revokedAt").is_null() && k.at("expired") == false)
        .filter_map(|k| Some((k.at("label").as_str()?, k.at("id").as_str()?)))
        .collect();
    live.sort_unstable();
    if live.len() >= KEY_LIMIT {
        cx.client
            .delete(owner, &format!("{OWNER_KEYS}/{}", nth(&live, 0)?.1))?
            .expect(204)?;
    }
    Ok(())
}

fn newest(cx: &Context<'_>, owner: As<'_>) -> anyhow::Result<()> {
    let list = cx.client.unrecorded()?.get(owner, OWNER_KEYS)?.expect(200)?;
    let key = list.json()?.at("keys").at(0);
    let seen = json!({"label": key.at("label"), "scopes": key.at("scopes"), "uses": key.at("uses")});
    cx.client.observe(OWNER_KEYS, seen);
    Ok(())
}

fn bearer_keys(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = owner(cx);
    let owner = As::Cookie(&owner);
    room(cx, owner)?;
    let script = json!({"label": "Plugin report", "scopes": ["admin"]});
    let (id, secret) = created(&cx.client.post(owner, OWNER_KEYS, &script)?.expect(201)?)?;
    let key = As::Bearer(&secret);
    refused(&cx.client.get(key, ADMIN)?, 403, "api_key_scope")?;
    logged(cx, owner, OWNER_KEYS, 1)?;
    refused(
        &cx.client.post_raw(key, ADMIN, "application/wasm", b"x")?,
        403,
        "api_key_scope",
    )?;
    logged(cx, owner, OWNER_KEYS, 2)?;
    refused(&cx.client.get(key, HELLO)?, 403, "api_key_scope")?;
    logged(cx, owner, OWNER_KEYS, 3)?;
    newest(cx, owner)?;
    let unformed = format!("Bearer wpk_{}", "A".repeat(42));
    let agent = format!("Bearer wpa_{}", "A".repeat(43));
    for header in ["Basic eDp5", unformed.as_str(), agent.as_str()] {
        let listed = cx
            .client
            .send(Method::GET, owner, ADMIN, None, &[("Authorization", header)])?
            .expect(200)?;
        ensure!(listed.json()?.at("plugins").is_array(), "{}", listed.json()?);
    }
    cx.client.delete(owner, &format!("{OWNER_KEYS}/{id}"))?.expect(204)?;
    refused(&cx.client.get(key, ADMIN)?, 401, "api_key_invalid")?;
    Ok(())
}

fn cookie_key(cx: &Context<'_>) -> anyhow::Result<()> {
    let script = json!({"label": "Plugin cookie", "scopes": ["library:read"]});
    let (id, secret) = created(&cx.client.post(cx.reader(), READER_KEYS, &script)?.expect(201)?)?;
    let cookie = format!("wordperch-reader={secret}");
    let key = As::Cookie(&cookie);
    ensure!(
        install(cx, "view-lab", VIEW_LAB, &[])? == "ACTIVE",
        "view lab didn't start"
    );
    let mine = cx.client.get(key, "/api/v2/me/plugins")?.expect(200)?;
    ensure!(mine.json()?.is_object(), "{}", mine.json()?);
    let settings = cx.client.get(key, &format!("{VIEWS}?slot=settings"))?.expect(200)?;
    ensure!(
        settings.json()?.at("views").as_array().map_or(0, Vec::len) == 1,
        "{}",
        settings.json()?
    );
    let add = json!({"slot": "settings", "action": "add"});
    cx.client
        .post(key, &format!("{VIEWS}/{VIEW_LAB}/counter/actions"), &add)?
        .expect(200)?;
    let place = format!("{VIEWS}?slot=reader&book={}&href=chapter-1.xhtml", cx.book);
    let shown = cx.client.get(key, &place)?.expect(200)?;
    ensure!(
        shown
            .json()?
            .at("views")
            .at(0)
            .at("node")
            .at("children")
            .at(0)
            .at("text")
            == "title=withheld",
        "{}",
        shown.json()?
    );
    let found = cx
        .client
        .get(key, &format!("/api/v2/books/{}/suggestions", cx.book))?
        .expect(200)?;
    ensure!(*found.json()?.at("suggestions") == json!([]), "{}", found.json()?);
    cx.client.get(key, "/api/v2/providers")?.expect(200)?;
    refused(&cx.client.get(key, HELLO)?, 404, "plugin_endpoint_not_found")?;
    cx.client.get(key, AUTOMATIONS)?.expect(200)?;
    let list = cx.client.get(cx.reader(), READER_KEYS)?.expect(200)?;
    ensure!(
        list.json()?.at("keys").at(0).at("uses") == 0,
        "a key in a cookie was logged: {}",
        list.json()?
    );
    cx.client
        .delete(cx.reader(), &format!("{READER_KEYS}/{id}"))?
        .expect(204)?;
    refused(&cx.client.get(key, "/api/v2/me/plugins")?, 401, "sign_in_required")?;
    refused(
        &cx.client.get(key, &format!("{VIEWS}?slot=settings"))?,
        401,
        "sign_in_required",
    )?;
    remove(cx, VIEW_LAB)
}

fn borrowed(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(other) = cx.state.get("other") else {
        return Ok(());
    };
    let other = As::Cookie(&other);
    let me = text(cx.client.get(other, "/api/v2/me")?.expect(200)?.json()?, "id")?;
    ensure!(
        install(cx, "view-lab", VIEW_LAB, &[])? == "ACTIVE",
        "view lab didn't start"
    );
    let detail = format!("{VIEWS}?slot=book_detail&book={}", cx.book);
    let place = format!("{VIEWS}?slot=reader&book={}&href=chapter-1.xhtml", cx.book);
    let suggestions = format!("/api/v2/books/{}/suggestions", cx.book);
    refused(&cx.client.get(other, &detail)?, 404, "book_not_found")?;
    let loans = format!("/api/v2/books/{}/loans", cx.book);
    let made = send(cx, Method::POST, cx.reader(), &loans, &json!({"borrower": me}))?.expect(201)?;
    let loan = made
        .json()?
        .at("lent")
        .at(0)
        .at("id")
        .as_str()
        .context("no loan")?
        .to_owned();
    for path in [&detail, &place, &suggestions] {
        cx.client.get(other, path)?.expect(200)?;
    }
    let shown = cx.client.get(other, &place)?.expect(200)?;
    ensure!(
        shown
            .json()?
            .at("views")
            .at(0)
            .at("node")
            .at("children")
            .at(0)
            .at("text")
            == "title=withheld",
        "{}",
        shown.json()?
    );
    cx.client
        .delete(cx.reader(), &format!("/api/v2/loans/{loan}"))?
        .expect(204)?;
    refused(&cx.client.get(other, &detail)?, 404, "book_not_found")?;
    refused(&cx.client.get(other, &suggestions)?, 404, "book_not_found")?;
    remove(cx, VIEW_LAB)
}

fn hooked(cx: &Context<'_>) -> anyhow::Result<()> {
    let grants = ["events:book.finished", "events:highlight.created", "storage"];
    ensure!(
        install(cx, "hook-recorder", HOOKS, &grants)? == "ACTIVE",
        "the hook recorder didn't start"
    );
    let offered = cx.client.get(cx.reader(), AUTOMATIONS)?.expect(200)?;
    ensure!(
        offered.json()?.to_string().contains(HOOKS),
        "the hook isn't offered: {}",
        offered.json()?
    );
    next_second();
    let hook = json!({"target": "hook", "label": "Recorder", "events": ["highlight.created"],
                      "plugin": HOOKS, "hook": "recorder"});
    let made = send(cx, Method::POST, cx.reader(), AUTOMATIONS, &hook)?.expect(201)?;
    let at = format!("{AUTOMATIONS}/{}", text(made.json()?.at("automation"), "id")?);
    cx.client
        .post(cx.reader(), &format!("{at}/test"), &json!({}))?
        .expect(200)?;
    let (_, href) = cx.chapter()?;
    let note = json!({"href": href, "start": 0, "end": 4, "quote": "Mara left", "body": ""});
    let notes = format!("/api/v2/books/{}/notes", cx.book);
    let note = text(
        send(cx, Method::POST, cx.reader(), &notes, &note)?
            .expect(201)?
            .json()?,
        "id",
    )?;
    let deliveries = format!("{at}/deliveries");
    cx.client.wait_for(cx.reader(), &deliveries, 30, delivered)?;
    crate::clock::pause(std::time::Duration::from_millis(1_000));
    cx.client.get(cx.reader(), &deliveries)?.expect(200)?;
    cx.client.get(cx.reader(), AUTOMATIONS)?.expect(200)?;
    cx.client.delete(cx.reader(), &at)?.expect(204)?;
    cx.client
        .delete(cx.reader(), &format!("/api/v2/notes/{note}"))?
        .expect(204)?;
    remove(cx, HOOKS)
}

fn delivered(reply: &Reply) -> bool {
    reply.body.as_ref().is_some_and(|b: &Value| {
        b.at("deliveries")
            .as_array()
            .is_some_and(|d| d.iter().any(|d| d.at("state") == "delivered"))
    })
}
