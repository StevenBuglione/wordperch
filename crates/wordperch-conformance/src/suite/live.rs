//! A reader's library before their first catalogue sync finishes, listed live from Kavita. `serve.py` signed the
//! Kavita account `third` in and held its first sync back: a paused `Seeded: …` job on its subject, which no server
//! runs and no request replaces, and which the owner cancels at the end. Their catalogue is never ready, so every
//! list comes from the stand-in's Archive: the shelf a page at a time with `live.` cursors, filters Kavita can't
//! apply, one writer's series, a search, the same for a paired TV, Home and its searches, Kavita's writers and
//! collections, and a reading app's feeds.

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::annotations::pair_tv;
use super::opds::{basic, feed, get, links, password};
use super::{Context, Scenario, cookie, refused, text};
use crate::client::As;

/// The held-back reader's Kavita key (`intelligence_demo.KAVITA_ACCOUNTS["third"]`).
const LIVE: &str = "synthetic-third";
/// The paused sync that holds the reader's first one back (`serve.py`'s `LIVE_SYNC`).
const HELD: &str = "5ef04000-0000-4000-8000-000000000001";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "before the first sync the shelf comes live from Kavita",
            run: shelf,
        },
        Scenario {
            name: "before the first sync Home comes live from Kavita",
            run: home,
        },
        Scenario {
            name: "before the first sync writers, series and reading apps come live",
            run: lists,
        },
    ]
}

/// The held-back reader's session, signed in once.
fn reader(cx: &Context<'_>) -> anyhow::Result<String> {
    if let Some(session) = cx.state.get("live") {
        return Ok(session);
    }
    cx.pace("reader-sign-in", 1)?;
    let signed = cx
        .client
        .post(As::Nobody, "/api/v2/auth/kavita", &json!({ "key": LIVE }))?
        .expect(200)?;
    let session = cookie(&signed, "wordperch-reader")?;
    cx.state.set("live", session.clone());
    Ok(session)
}

fn books(page: &Value) -> usize {
    page["books"].as_array().map_or(0, Vec::len)
}

/// The shelf as the reader and as their TV: Kavita's newest series a page at a time, the second page from the first
/// one's `live.` cursor, which neither another list nor the other device may continue.
fn shelf(cx: &Context<'_>) -> anyhow::Result<()> {
    let me = reader(cx)?;
    pair_tv(cx, As::Cookie(&me), "live-tv", "live-tv-id")?;
    let tv = cx.state.get("live-tv").context("no TV paired")?;
    let mut cursors = Vec::new();
    for (who, path) in [
        (As::Cookie(&me), "/api/v2/books"),
        (As::Cookie(&tv), "/api/v2/display/books"),
    ] {
        let first = cx.client.get(who, path)?.expect(200)?;
        let page = first.json()?;
        let next = text(page, "nextCursor")?;
        ensure!(
            next.starts_with("live.")
                && books(page) == 30
                && page["total"] == 40
                && page["libraries"] == json!(["Archive"])
                && page["syncing"].is_null(),
            "the live shelf: {page}"
        );
        let second = cx.client.get(who, &format!("{path}?cursor={next}"))?.expect(200)?;
        ensure!(
            books(second.json()?) == 10 && second.json()?["nextCursor"].is_null(),
            "the live shelf's last page: {}",
            second.json()?
        );
        refused(
            &cx.client.get(who, &format!("{path}?cursor={next}&sort=title"))?,
            422,
            "invalid_catalog_cursor",
        )?;
        filters(cx, who, path)?;
        cursors.push(next);
    }
    // Each device's cursor is its own.
    refused(
        &cx.client
            .get(As::Cookie(&tv), &format!("/api/v2/display/books?cursor={}", cursors[0]))?,
        422,
        "invalid_catalog_cursor",
    )?;
    refused(
        &cx.client
            .get(As::Cookie(&me), &format!("/api/v2/books?cursor={}", cursors[1]))?,
        422,
        "invalid_catalog_cursor",
    )
}

/// What Kavita can't filter is an empty first page; a writer's series and a search are Kavita's.
fn filters(cx: &Context<'_>, who: As<'_>, path: &str) -> anyhow::Result<()> {
    for query in ["status=reading", "series=2", "status=finished&sort=title"] {
        let empty = cx.client.get(who, &format!("{path}?{query}"))?.expect(200)?;
        ensure!(
            books(empty.json()?) == 0 && empty.json()?["total"] == 0,
            "{query}: {}",
            empty.json()?
        );
    }
    for query in [
        "status=reading&cursor=x",
        "series=2&cursor=live.AAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
    ] {
        refused(
            &cx.client.get(who, &format!("{path}?{query}"))?,
            422,
            "invalid_catalog_cursor",
        )?;
    }
    for cursor in ["x", "live.x", "live.AAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"] {
        refused(
            &cx.client.get(who, &format!("{path}?cursor={cursor}"))?,
            422,
            "invalid_catalog_cursor",
        )?;
    }
    refused(
        &cx.client.get(who, &format!("{path}?shelf=shelf-nothing-like-this"))?,
        404,
        "shelf_not_found",
    )?;
    let written = cx.client.get(who, &format!("{path}?author=13"))?.expect(200)?;
    ensure!(books(written.json()?) == 30, "one writer's series: {}", written.json()?);
    let missing = cx.client.get(who, &format!("{path}?author=nobody"))?;
    ensure!(missing.status >= 400, "a writer Kavita can't have: {}", missing.status);
    for (query, found) in [
        ("harbour", 3),
        ("lantern", 2),
        ("%C3%96lberg", 1),
        ("nothing+like+it", 0),
    ] {
        let page = cx.client.get(who, &format!("{path}?query={query}"))?.expect(200)?;
        ensure!(
            books(page.json()?) == found && page.json()?["total"].is_null(),
            "{query}: {}",
            page.json()?
        );
    }
    Ok(())
}

/// Home for the reader and their TV: Kavita's newest series; and Home's searches, which a reader may make 100
/// characters long and a TV longer.
fn home(cx: &Context<'_>) -> anyhow::Result<()> {
    let me = reader(cx)?;
    let tv = cx.state.get("live-tv").context("no TV paired")?;
    let first = cx.client.get(As::Cookie(&me), "/api/v2/home")?.expect(200)?;
    let page = first.json()?;
    ensure!(
        books(page) == 40 && page["shelves"] == json!([]) && page["libraryOffline"] == false,
        "the live Home: {page}"
    );
    // Nothing can be prepared before the sync, so the newest series leads.
    let book = text(&page["books"][0], "id")?;
    for (who, path) in [
        (As::Cookie(&me), "/api/v2/home"),
        (As::Cookie(&tv), "/api/v2/display/home"),
    ] {
        let home = cx
            .client
            .get(who, &format!("{path}?utcOffset=-300&wpm=200"))?
            .expect(200)?;
        ensure!(
            home.json()?["featured"]["id"] == book.as_str(),
            "the newest series leads Home: {}",
            home.json()?
        );
        searches(cx, who, path)?;
    }
    let long = "a".repeat(101);
    refused(
        &cx.client.get(As::Nobody, &format!("/api/v2/home?query={long}"))?,
        422,
        "invalid_catalog_query",
    )?;
    refused(
        &cx.client.get(As::Cookie(&me), &format!("/api/v2/home?query={long}"))?,
        422,
        "invalid_catalog_query",
    )?;
    cx.client
        .get(As::Cookie(&me), &format!("/api/v2/home?query=+{}+", "a".repeat(100)))?
        .expect(200)?;
    cx.client
        .get(As::Cookie(&tv), &format!("/api/v2/display/home?query={long}"))?
        .expect(200)?;
    Ok(())
}

/// Home's searches: Kavita's matches in the reader's libraries, with nothing but the books, the places and the notes.
fn searches(cx: &Context<'_>, who: As<'_>, path: &str) -> anyhow::Result<()> {
    for (query, found) in [
        ("harbour", 3),
        ("+lantern+", 2),
        ("nothing+like+it", 0),
        ("+", 40),
        // Escapes, a byte that isn't UTF-8, whitespace escaped and digits of another script, as Netty decodes them.
        ("harb%6Fur", 3),
        ("%09lantern%20&wpm=%D9%A2%D9%A5%D9%A0", 2),
        ("%C3%96lberg", 1),
        ("%e9", 0),
        ("%20%0A", 40),
    ] {
        let home = cx.client.get(who, &format!("{path}?query={query}"))?.expect(200)?;
        ensure!(books(home.json()?) == found, "{query}: {}", home.json()?);
    }
    let reply = cx
        .client
        .unlisted(Method::GET, who, &format!("{path}?query=%ZZ"), &[])?;
    ensure!(reply.status == 400, "an undecodable search: {}", reply.status);
    Ok(())
}

/// Kavita's writers and collections stand for the catalogue's, and a reading app's feeds come live too.
fn lists(cx: &Context<'_>) -> anyhow::Result<()> {
    let me = reader(cx)?;
    let tv = cx.state.get("live-tv").context("no TV paired")?;
    for (who, prefix) in [(As::Cookie(&me), "/api/v2"), (As::Cookie(&tv), "/api/v2/display")] {
        let authors = cx.client.get(who, &format!("{prefix}/authors"))?.expect(200)?;
        let names: Vec<&str> = authors.json()?["authors"]
            .as_array()
            .context("no authors")?
            .iter()
            .filter_map(|a| a["name"].as_str())
            .collect();
        ensure!(
            names.len() == 9 && names.first() == Some(&"Ana Ruiz") && names.contains(&"zoë quill"),
            "Kavita's writers: {names:?}"
        );
        let series = cx.client.get(who, &format!("{prefix}/series"))?.expect(200)?;
        ensure!(
            series.json()?["series"].as_array().is_some_and(|s| s.len() == 3),
            "Kavita's collections: {}",
            series.json()?
        );
    }
    cx.pace("reading-apps", 12)?;
    let (_, login, secret) = password(cx, As::Cookie(&me), "Live reader")?;
    let auth = basic(&login, &secret);
    let app = Some(auth.as_str());
    let first = feed(get(cx, app, "/opds/recent")?)?;
    let next = links(&first, "/opds/recent?cursor=").pop().context("no next page")?;
    ensure!(next.starts_with("live."), "the feed's next page: {next}");
    feed(get(cx, app, &format!("/opds/recent?cursor={next}"))?)?;
    refused(
        &get(cx, app, "/opds/recent?cursor=live.nonsense")?,
        422,
        "invalid_catalog_cursor",
    )?;
    for path in [
        "/opds/reading",
        "/opds/series",
        "/opds/authors",
        "/opds/search?q=harbour",
        "/opds/search?q=lantern",
        "/opds/search?q=",
    ] {
        feed(get(cx, app, path)?)?;
    }
    // The owner cancels the held-back sync, so Admin → Jobs holds only its own seeded jobs to move; nothing asks for
    // this reader's library again.
    cx.client
        .post(
            As::Cookie(&cx.owner_cookie()),
            &format!("/api/v2/admin/jobs/{HELD}/cancel"),
            &json!({}),
        )?
        .expect(200)?;
    Ok(())
}
