//! Scripts' API keys on every route a key may call (Kotlin `ApiRoutes`), checked before the route runs: a reader's
//! key and the owner's, each allowed where its scopes reach and refused elsewhere, every use in its log (M10 slice
//! 3a). A reader's key in the reader cookie acts as its reader.

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::json;

use super::{Context, Scenario, refused, text};
use crate::client::{As, NO_ORIGIN, Reply};

const ADMIN: &str = "/api/v2/admin/keys";
const MINE: &str = "/api/v2/me/keys";
const NOTE: &str = "5ef03a00-0000-4000-8000-000000000001";
const MISSING: &str = "5ef03a00-0000-4000-8000-0000000000ff";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a reader's key on every route it may call",
            run: reader_key,
        },
        Scenario {
            name: "a reader's key in the reader cookie",
            run: cookie_key,
        },
        Scenario {
            name: "the owner's key on every Admin route it may call",
            run: owner_key,
        },
    ]
}

/// A key made from `list` with `scopes`: its id and secret.
fn made(cx: &Context<'_>, who: As<'_>, list: &str, label: &str, scopes: &[&str]) -> anyhow::Result<(String, String)> {
    let reply = cx
        .client
        .post(who, list, &json!({"label": label, "scopes": scopes}))?
        .expect(201)?;
    let body = reply.json()?;
    let id = body["key"]["id"].as_str().context("the new key has no id")?.to_owned();
    Ok((id, text(body, "secret")?))
}

/// Waits, without recording, until key `id` on `list` has `uses` uses: the server logs each beside its reply, so
/// waiting for each keeps the log in the order the uses were made.
fn used(cx: &Context<'_>, who: As<'_>, list: &str, id: &str, uses: u64) -> anyhow::Result<()> {
    cx.client.wait_for(who, list, 10, |r| {
        r.body.as_ref().is_some_and(|b| {
            b["keys"]
                .as_array()
                .and_then(|keys| keys.iter().find(|k| k["id"] == id))
                .is_some_and(|k| k["uses"].as_u64() == Some(uses))
        })
    })
}

/// A key's uses, counted as they are made and waited for in order.
struct Uses<'c, 'a> {
    cx: &'c Context<'a>,
    who: As<'c>,
    list: &'static str,
    id: String,
    count: u64,
}

impl Uses<'_, '_> {
    /// `reply`, once the server has logged it.
    fn logged(&mut self, reply: Reply) -> anyhow::Result<Reply> {
        self.count += 1;
        used(self.cx, self.who, self.list, &self.id, self.count)?;
        Ok(reply)
    }

    /// A `GET` of `path` that isn't recorded, for a reply that differs by a second between runs: still a use.
    fn unrecorded(&mut self, key: As<'_>, path: &str) -> anyhow::Result<()> {
        self.cx.client.wait_for(key, path, 10, |r| r.status == 200)?;
        self.count += 1;
        used(self.cx, self.who, self.list, &self.id, self.count)
    }

    /// The key's uses all logged and its last use set. Each use's method, path and status are compared in
    /// `api_key_use` after the run; the list itself isn't recorded, since keys made in the same second list in
    /// the order of their random ids.
    fn listed(&self) -> anyhow::Result<()> {
        let id = self.id.as_str();
        self.cx.client.wait_for(self.who, self.list, 10, |r| {
            r.body
                .as_ref()
                .and_then(|b| b["keys"].as_array()?.iter().find(|k| k["id"] == id).cloned())
                .is_some_and(|k| k["uses"].as_u64() == Some(self.count) && k["lastUsedAt"].is_number())
        })
    }
}

fn reader_key(cx: &Context<'_>) -> anyhow::Result<()> {
    let all = ["library:read", "notes:read", "notes:write", "progress:read"];
    let (id, secret) = made(cx, cx.reader(), MINE, "Every reading route", &all)?;
    let key = As::Bearer(&secret);
    let mut uses = Uses {
        cx,
        who: cx.reader(),
        list: MINE,
        id,
        count: 0,
    };
    let (edition, href) = cx.chapter()?;
    let book = &cx.book;
    for path in [
        "/api/v2/books".to_owned(),
        "/api/v2/home".to_owned(),
        "/api/v2/search?query=lantern".to_owned(),
        "/api/v2/series".to_owned(),
        "/api/v2/authors".to_owned(),
        format!("/api/v2/books/{book}/detail"),
        format!("/api/v2/books/{book}/notes"),
        format!("/api/v2/books/{book}/bookmarks"),
        "/api/v2/notebook".to_owned(),
        "/api/v2/notes/search?q=lantern".to_owned(),
        "/api/v2/highlights".to_owned(),
        "/api/v2/highlights/export?format=markdown".to_owned(),
    ] {
        uses.logged(cx.client.get(key, &path)?.expect(200)?)?;
    }
    // A finished book's time is the second each server wrote it.
    uses.unrecorded(key, "/api/v2/me/stats")?;
    for path in ["cover", "next-issue"] {
        let reply = uses.logged(cx.client.get(key, &format!("/api/v2/books/{book}/{path}"))?)?;
        ensure!(reply.status != 403, "the key couldn't read the book's {path}");
    }
    let progress = uses.logged(cx.client.get(key, &format!("/api/v2/editions/{edition}/progress"))?)?;
    ensure!(matches!(progress.status, 200 | 204), "progress: {}", progress.status);
    writes(cx, &mut uses, key, &href)?;
    // Where the key's scopes don't reach.
    let admin = uses.logged(cx.client.get(key, "/api/v2/admin/readers")?)?;
    refused(&admin, 403, "api_key_scope")?;
    let owners = uses.logged(cx.client.get(key, "/api/v2/admin/settings")?)?;
    refused(&owners, 403, "api_key_scope")?;
    narrow(cx, &edition)?;
    uses.listed()?;
    cx.client
        .delete(cx.reader(), &format!("{MINE}/{}", uses.id))?
        .expect(204)?;
    refused(&cx.client.get(key, "/api/v2/books")?, 401, "api_key_invalid")?;
    Ok(())
}

/// A note and a bookmark made, changed and deleted with the key alone: no `Origin`, no cookie.
fn writes(cx: &Context<'_>, uses: &mut Uses<'_, '_>, key: As<'_>, href: &str) -> anyhow::Result<()> {
    let book = &cx.book;
    let note = json!({"id": NOTE, "href": href, "start": 0, "end": 24, "quote": "Mara", "body": "From a script"});
    let notes = format!("/api/v2/books/{book}/notes");
    uses.logged(
        cx.client
            .send(Method::POST, key, &notes, Some(&note), &[NO_ORIGIN])?
            .expect(201)?,
    )?;
    let path = format!("/api/v2/notes/{NOTE}");
    let changed = json!({"body": "Changed by a script"});
    uses.logged(
        cx.client
            .send(Method::PATCH, key, &path, Some(&changed), &[NO_ORIGIN])?
            .expect(200)?,
    )?;
    uses.logged(cx.client.get(key, &format!("{path}/revisions"))?.expect(200)?)?;
    uses.logged(
        cx.client
            .send(Method::DELETE, key, &path, None, &[NO_ORIGIN])?
            .expect(204)?,
    )?;
    let place = json!({"href": href, "offset": 11, "excerpt": "A script's place"});
    let bookmarks = format!("/api/v2/books/{book}/bookmarks");
    let mark = uses.logged(
        cx.client
            .send(Method::POST, key, &bookmarks, Some(&place), &[NO_ORIGIN])?
            .expect(201)?,
    )?;
    let mark = text(mark.json()?, "id")?;
    uses.logged(
        cx.client
            .send(
                Method::DELETE,
                key,
                &format!("/api/v2/bookmarks/{mark}"),
                None,
                &[NO_ORIGIN],
            )?
            .expect(204)?,
    )?;
    Ok(())
}

/// A key that may only read the library: the reader's notes and places are out of its reach.
fn narrow(cx: &Context<'_>, edition: &str) -> anyhow::Result<()> {
    let (id, secret) = made(cx, cx.reader(), MINE, "Library only", &["library:read"])?;
    let key = As::Bearer(&secret);
    let mut uses = Uses {
        cx,
        who: cx.reader(),
        list: MINE,
        id,
        count: 0,
    };
    uses.logged(cx.client.get(key, "/api/v2/books")?.expect(200)?)?;
    let book = &cx.book;
    for path in [
        format!("/api/v2/books/{book}/notes"),
        "/api/v2/highlights".to_owned(),
        format!("/api/v2/editions/{edition}/progress"),
    ] {
        refused(&uses.logged(cx.client.get(key, &path)?)?, 403, "api_key_scope")?;
    }
    let note = json!({"href": "x", "start": 0, "end": 1, "quote": "M", "body": "No"});
    let write = cx.client.send(
        Method::POST,
        key,
        &format!("/api/v2/books/{book}/notes"),
        Some(&note),
        &[NO_ORIGIN],
    )?;
    refused(&uses.logged(write)?, 403, "api_key_scope")?;
    uses.listed()?;
    cx.client
        .delete(cx.reader(), &format!("{MINE}/{}", uses.id))?
        .expect(204)?;
    Ok(())
}

fn cookie_key(cx: &Context<'_>) -> anyhow::Result<()> {
    let (id, secret) = made(cx, cx.reader(), MINE, "In the cookie", &["library:read"])?;
    let jar = format!("wordperch-reader={secret}");
    let key = As::Cookie(&jar);
    // The key signs its reader in, without counting as a use of it.
    let me = cx.client.get(key, "/api/v2/me")?.expect(200)?;
    ensure!(
        me.json()?["role"] == "reader",
        "the key isn't its reader: {}",
        me.json()?
    );
    cx.client.get(key, "/api/v2/books")?.expect(200)?;
    cx.client.get(key, "/api/v2/highlights")?.expect(200)?;
    // The reader's keys list in the order of their random ids where they were made in the same second.
    cx.client.wait_for(key, MINE, 10, |r| r.status == 200)?;
    cx.client.get(key, "/api/v2/me/sign-in")?.expect(200)?;
    // An `Authorization` that isn't a key in form changes nothing.
    for header in ["Basic d3A6eA==", "Bearer wpk_short", "Bearer wpa_not-a-key"] {
        cx.client
            .send(
                Method::GET,
                cx.reader(),
                "/api/v2/books",
                None,
                &[("Authorization", header)],
            )?
            .expect(200)?;
    }
    // A key in form the server never made is refused, before the reader's own cookie is read.
    let stranger = format!("Bearer wpk_{}", "Q".repeat(43));
    let unknown = cx.client.send(
        Method::GET,
        cx.reader(),
        "/api/v2/books",
        None,
        &[("Authorization", &stranger)],
    )?;
    refused(&unknown, 401, "api_key_invalid")?;
    cx.client
        .wait_for(cx.reader(), MINE, 10, |r| {
            r.body
                .as_ref()
                .and_then(|b| b["keys"].as_array()?.iter().find(|k| k["id"] == id.as_str()).cloned())
                .is_some_and(|k| k["uses"].as_u64() == Some(0) && k["lastUsedAt"].is_null())
        })
        .context("the cookie's key was logged")?;
    cx.client.delete(cx.reader(), &format!("{MINE}/{id}"))?.expect(204)?;
    refused(&cx.client.get(key, "/api/v2/books")?, 401, "sign_in_required")?;
    Ok(())
}

fn owner_key(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    let owner = As::Cookie(&owner);
    // The owner's keys are at their limit after `keys`: its last one goes to make room. The list isn't recorded:
    // the batch made in one second lists in the order of its random ids.
    let replacement = std::cell::RefCell::new(None);
    cx.client.wait_for(owner, ADMIN, 10, |r| {
        let found = r.body.as_ref().and_then(|b| {
            let keys = b["keys"].as_array()?;
            let key = keys
                .iter()
                .find(|k| k["label"] == "Replacement" && k["revokedAt"].is_null())?;
            key["id"].as_str().map(str::to_owned)
        });
        *replacement.borrow_mut() = found;
        true
    })?;
    if let Some(live) = replacement.into_inner() {
        cx.client.delete(owner, &format!("{ADMIN}/{live}"))?.expect(204)?;
    }
    let (id, secret) = made(cx, owner, ADMIN, "Every Admin route", &["admin"])?;
    let key = As::Bearer(&secret);
    let mut uses = Uses {
        cx,
        who: owner,
        list: ADMIN,
        id,
        count: 0,
    };
    for path in [
        "/api/v2/admin/readers",
        "/api/v2/admin/settings",
        "/api/v2/admin/feedback",
        "/api/v2/admin/libraries",
        "/api/v2/admin/intelligence/usage",
        "/api/v2/admin/agent-runtime",
    ] {
        uses.logged(cx.client.get(key, path)?.expect(200)?)?;
    }
    // `prepare`'s page jobs end in whichever second each server draws them, so they list in another order.
    uses.unrecorded(key, "/api/v2/admin/jobs")?;
    // Changes with the key alone, each refused for what it names rather than for who asks.
    for (method, path, body) in [
        (
            Method::PATCH,
            format!("/api/v2/admin/feedback/{MISSING}"),
            Some(json!({"read": true})),
        ),
        (Method::POST, format!("/api/v2/admin/jobs/{MISSING}/cancel"), None),
        (
            Method::PUT,
            format!("/api/v2/admin/libraries/{MISSING}"),
            Some(json!({"enabled": true})),
        ),
    ] {
        let reply = cx.client.send(method, key, &path, body.as_ref(), &[NO_ORIGIN])?;
        ensure!(
            !matches!(reply.status, 401 | 403),
            "{path}: the owner's key was refused ({})",
            reply.status
        );
        uses.logged(reply)?;
    }
    for path in ["/api/v2/books", ADMIN, "/api/v2/highlights"] {
        refused(&uses.logged(cx.client.get(key, path)?)?, 403, "api_key_scope")?;
    }
    // Intelligence's page reads the owner's cookie itself, so the key, though allowed there, isn't the owner.
    let models = uses.logged(cx.client.get(key, "/api/v2/admin/intelligence")?)?;
    refused(&models, 403, "owner_required")?;
    // Paths outside the API are no key's either.
    let health = uses.logged(cx.client.get(key, "/health/live")?)?;
    ensure!(health.status == 403, "health with a key: {}", health.status);
    uses.listed()?;
    cx.client.delete(owner, &format!("{ADMIN}/{}", uses.id))?.expect(204)?;
    refused(&cx.client.get(key, "/api/v2/admin/settings")?, 401, "api_key_invalid")?;
    Ok(())
}
