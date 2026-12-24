use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::annotations::pair_tv;
use super::opds::{basic, feed, get, links, password};
use super::{Context, Scenario, nth, refused, text};
use crate::client::As;
use crate::json::Lookup as _;

const LIVE: &str = "third";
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

fn reader(cx: &Context<'_>) -> anyhow::Result<String> {
    if let Some(session) = cx.state.get("live") {
        return Ok(session);
    }
    let session = cx.sign_in(LIVE)?;
    cx.state.set("live", session.clone());
    Ok(session)
}

fn books(page: &Value) -> usize {
    page.at("books").as_array().map_or(0, Vec::len)
}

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
                && page.at("total") == 40
                && *page.at("libraries") == json!(["Archive"])
                && page.at("syncing").is_null(),
            "the live shelf: {page}"
        );
        let second = cx.client.get(who, &format!("{path}?cursor={next}"))?.expect(200)?;
        ensure!(
            books(second.json()?) == 10 && second.json()?.at("nextCursor").is_null(),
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
    refused(
        &cx.client.get(
            As::Cookie(&tv),
            &format!("/api/v2/display/books?cursor={}", nth(&cursors, 0)?),
        )?,
        422,
        "invalid_catalog_cursor",
    )?;
    refused(
        &cx.client
            .get(As::Cookie(&me), &format!("/api/v2/books?cursor={}", nth(&cursors, 1)?))?,
        422,
        "invalid_catalog_cursor",
    )
}

fn filters(cx: &Context<'_>, who: As<'_>, path: &str) -> anyhow::Result<()> {
    for query in ["status=reading", "series=2", "status=finished&sort=title"] {
        let empty = cx.client.get(who, &format!("{path}?{query}"))?.expect(200)?;
        ensure!(
            books(empty.json()?) == 0 && empty.json()?.at("total") == 0,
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
            books(page.json()?) == found && page.json()?.at("total").is_null(),
            "{query}: {}",
            page.json()?
        );
    }
    Ok(())
}

fn home(cx: &Context<'_>) -> anyhow::Result<()> {
    let me = reader(cx)?;
    let tv = cx.state.get("live-tv").context("no TV paired")?;
    let first = cx.client.get(As::Cookie(&me), "/api/v2/home")?.expect(200)?;
    let page = first.json()?;
    ensure!(
        books(page) == 40 && *page.at("shelves") == json!([]) && page.at("libraryOffline") == false,
        "the live Home: {page}"
    );
    let book = text(page.at("books").at(0), "id")?;
    for (who, path) in [
        (As::Cookie(&me), "/api/v2/home"),
        (As::Cookie(&tv), "/api/v2/display/home"),
    ] {
        let home = cx
            .client
            .get(who, &format!("{path}?utcOffset=-300&wpm=200"))?
            .expect(200)?;
        ensure!(
            home.json()?.at("featured").at("id") == book.as_str(),
            "the newest series leads Home: {}",
            home.json()?
        );
        searches(cx, who, path)?;
    }
    let long = "a".repeat(101);
    refused(
        &cx.client.get(As::Nobody, &format!("/api/v2/home?query={long}"))?,
        401,
        "sign_in_required",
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

fn searches(cx: &Context<'_>, who: As<'_>, path: &str) -> anyhow::Result<()> {
    for (query, found) in [
        ("harbour", 3),
        ("+lantern+", 2),
        ("nothing+like+it", 0),
        ("+", 40),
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

fn lists(cx: &Context<'_>) -> anyhow::Result<()> {
    let me = reader(cx)?;
    let tv = cx.state.get("live-tv").context("no TV paired")?;
    for (who, prefix) in [(As::Cookie(&me), "/api/v2"), (As::Cookie(&tv), "/api/v2/display")] {
        let authors = cx.client.get(who, &format!("{prefix}/authors"))?.expect(200)?;
        let names: Vec<&str> = authors
            .json()?
            .at("authors")
            .as_array()
            .context("no authors")?
            .iter()
            .filter_map(|a| a.at("name").as_str())
            .collect();
        ensure!(
            names
                == [
                    "Lena Berg",
                    "Élodie Marchand",
                    "Dara Novak",
                    "Ben Okafor",
                    "Ivo Petrov",
                    "zoë quill",
                    "Ana Ruiz",
                    "Marta Silva",
                    "chen wei"
                ],
            "Kavita's writers: {names:?}"
        );
        let series = cx.client.get(who, &format!("{prefix}/series"))?.expect(200)?;
        ensure!(
            series.json()?.at("series").as_array().is_some_and(|s| s.len() == 3),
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
    cx.client
        .post(
            As::Cookie(&cx.owner_cookie()),
            &format!("/api/v2/admin/jobs/{HELD}/cancel"),
            &json!({}),
        )?
        .expect(200)?;
    Ok(())
}
