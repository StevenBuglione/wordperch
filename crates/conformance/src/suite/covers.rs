use std::collections::BTreeMap;

use anyhow::{Context as _, bail, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::annotations::{pair_tv, signed_out};
use super::settings::send;
use super::{Context, Scenario, refused, text};
use crate::client::{As, Reply};
use crate::json::Lookup as _;

const MISSING: &str = "00000000-0000-4000-8000-000000000000";
const WALL: &str = "/api/v2/showcase";
const NOT_A_KEY: (&str, &str) = ("Authorization", "Bearer not-an-api-key");

const OPENED: [(&str, &str); 5] = [
    ("Copper Hill", "image/jpeg"),
    ("Salt and Cedar", "image/gif"),
    ("Winter Quay", "image/webp"),
    ("Blue Hour", "image/png"),
    ("Harbour Lights 1", "image/png"),
];
const LACKING: [&str; 5] = ["Paper Lanterns", "Fennel & Fog", "Ölberg", "Kite Season", "Iron Meadow"];

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "the sign-in wall starts empty",
            run: empty_wall,
        },
        Scenario {
            name: "a book's cover, as the reader and their TV",
            run: covers,
        },
        Scenario {
            name: "the sign-in wall shows the covers readers opened, on both servers",
            run: wall,
        },
        Scenario {
            name: "covers asked for with an Authorization that is no API key go on the wall too",
            run: forwarded,
        },
        Scenario {
            name: "the owner turns the wall off and on",
            run: switched,
        },
        Scenario {
            name: "the wall fills up at 24 covers",
            run: full,
        },
    ]
}

fn browser(cx: &Context<'_>) -> anyhow::Result<String> {
    cx.state
        .get("other")
        .context("the admission scenario admitted no second reader")
}

fn shelf(cx: &Context<'_>, who: As<'_>) -> anyhow::Result<BTreeMap<String, String>> {
    let mut books = BTreeMap::new();
    let mut path = "/api/v2/books".to_owned();
    for _ in 0..10 {
        let page = cx.client.get(who, &path)?.expect(200)?;
        for book in page.json()?.at("books").as_array().context("no books")? {
            books.insert(text(book, "title")?, text(book, "id")?);
        }
        match page.json()?.at("nextCursor").as_str() {
            Some(cursor) => path = format!("/api/v2/books?cursor={cursor}"),
            None => return Ok(books),
        }
    }
    bail!("the shelf pages on and on")
}

fn book<'a>(books: &'a BTreeMap<String, String>, title: &str) -> anyhow::Result<&'a str> {
    books
        .get(title)
        .map(String::as_str)
        .with_context(|| format!("no {title} on the shelf"))
}

fn listed(reply: &Reply) -> anyhow::Result<Vec<String>> {
    reply
        .json()?
        .at("covers")
        .as_array()
        .context("the wall lists no covers")?
        .iter()
        .map(|c| c.as_str().map(str::to_owned).context("a cover isn't text"))
        .collect()
}

fn wall_is(cx: &Context<'_>, expected: usize) -> anyhow::Result<Vec<String>> {
    let plain = cx.client.get(As::Nobody, WALL)?.expect(200)?;
    let keyed = cx
        .client
        .send(Method::GET, As::Nobody, WALL, None, &[NOT_A_KEY])?
        .expect(200)?;
    ensure!(plain.json()? == keyed.json()?, "{} vs {}", plain.json()?, keyed.json()?);
    ensure!(
        plain.header_values("cache-control") == ["no-store"],
        "{:?}",
        plain.header_values("cache-control")
    );
    let covers = listed(&plain)?;
    let slots: Vec<String> = (0..expected).map(|n| format!("showcase/{n}")).collect();
    ensure!(covers == slots, "the wall lists {covers:?}, not {expected} slots");
    counted(cx, expected)?;
    Ok(covers)
}

fn counted(cx: &Context<'_>, expected: usize) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    cx.client
        .wait_for(As::Cookie(&owner), "/api/v2/admin/overview", 0, |r| {
            r.body
                .as_ref()
                .is_some_and(|b| b.at("signInCovers").as_u64() == u64::try_from(expected).ok())
        })
        .with_context(|| format!("Admin doesn't count {expected} covers on the wall"))
}

fn empty_wall(cx: &Context<'_>) -> anyhow::Result<()> {
    let wall = cx.client.get(As::Nobody, WALL)?.expect(200)?;
    ensure!(wall.json()?.at("name").is_string(), "{}", wall.json()?);
    wall_is(cx, 0)?;
    for slot in ["0", "23", "24", "-1", "%2B0", "007", "slot", "99999999999"] {
        refused(
            &cx.client.get(As::Nobody, &format!("{WALL}/{slot}"))?,
            404,
            "book_not_found",
        )?;
    }
    Ok(())
}

fn cover_path(base: &str, book: &str) -> String {
    if base.ends_with("/display") {
        format!("{base}/covers/{book}")
    } else {
        format!("{base}/books/{book}/cover")
    }
}

fn covers(cx: &Context<'_>) -> anyhow::Result<()> {
    let other = browser(cx)?;
    pair_tv(cx, As::Cookie(&other), "covers-tv", "covers-tv-id")?;
    let tv = cx.state.get("covers-tv").context("no TV paired")?;
    let books = shelf(cx, As::Cookie(&other))?;
    let private = cover_path("/api/v2", book(&books, OPENED[0].0)?);
    cx.client.get(As::Cookie(&other), &private)?.expect(200)?;
    wall_is(cx, 0)?;
    wall_setting(cx, true)?;
    wall_is(cx, 0)?;
    for (who, base) in [(As::Cookie(&other), "/api/v2"), (As::Cookie(&tv), "/api/v2/display")] {
        let first = book(&books, OPENED[0].0)?;
        signed_out(cx, &Method::GET, &cover_path(base, first), None)?;
        refused(&cx.client.get(who, &cover_path(base, MISSING))?, 404, "book_not_found")?;
        refused(&cx.client.get(who, &cover_path(base, cx.book))?, 404, "book_not_found")?;
        for (title, kind) in OPENED {
            let reply = cx
                .client
                .get(who, &cover_path(base, book(&books, title)?))?
                .expect(200)?;
            ensure!(
                reply.header_values("content-type") == [kind],
                "{title}: {:?}",
                reply.header_values("content-type")
            );
            ensure!(reply.raw.is_some(), "{title} has no cover");
        }
        for title in LACKING {
            refused(
                &cx.client.get(who, &cover_path(base, book(&books, title)?))?,
                404,
                "book_not_found",
            )?;
        }
        refused(
            &cx.client.get(who, &cover_path(base, book(&books, "Distant Bells")?))?,
            503,
            "upstream_unavailable",
        )?;
        let conditional = [
            ("If-None-Match", "*"),
            ("If-Modified-Since", "Sat, 01 Jan 2028 00:00:00 GMT"),
        ];
        cx.client
            .send(Method::GET, who, &cover_path(base, first), None, &conditional)?
            .expect(200)?;
    }
    Ok(())
}

fn wall(cx: &Context<'_>) -> anyhow::Result<()> {
    let other = browser(cx)?;
    let books = shelf(cx, As::Cookie(&other))?;
    let covers = wall_is(cx, OPENED.len())?;
    for ((title, kind), slot) in OPENED.into_iter().zip(&covers) {
        let cover = cx
            .client
            .get(As::Cookie(&other), &cover_path("/api/v2", book(&books, title)?))?
            .expect(200)?;
        let path = format!("/api/v2/{slot}");
        let plain = cx.client.get(As::Nobody, &path)?.expect(200)?;
        let keyed = cx
            .client
            .send(Method::GET, As::Nobody, &path, None, &[NOT_A_KEY])?
            .expect(200)?;
        for shown in [&plain, &keyed] {
            ensure!(shown.raw == cover.raw, "{slot} doesn't hold {title}'s cover");
            ensure!(
                shown.header_values("content-type") == [kind],
                "{slot}: {:?}",
                shown.header_values("content-type")
            );
            ensure!(
                shown.header_values("cache-control") == ["public, max-age=3600"],
                "{:?}",
                shown.header_values("cache-control")
            );
        }
        let conditional = [("If-Modified-Since", "Sat, 01 Jan 2028 00:00:00 GMT")];
        cx.client
            .send(Method::GET, As::Nobody, &path, None, &conditional)?
            .expect(200)?;
    }
    wall_is(cx, OPENED.len())?;
    refused(
        &cx.client.get(As::Nobody, &format!("{WALL}/{}", OPENED.len()))?,
        404,
        "book_not_found",
    )?;
    Ok(())
}

fn forwarded(cx: &Context<'_>) -> anyhow::Result<()> {
    let other = browser(cx)?;
    let books = shelf(cx, As::Cookie(&other))?;
    let path = cover_path("/api/v2", book(&books, "Harbour Lights 2")?);
    let served = cx
        .client
        .send(Method::GET, As::Cookie(&other), &path, None, &[NOT_A_KEY])?
        .expect(200)?;
    let covers = wall_is(cx, OPENED.len() + 1)?;
    let last = format!("/api/v2/{}", covers.last().context("an empty wall")?);
    ensure!(cx.client.get(As::Nobody, &last)?.expect(200)?.raw == served.raw);
    let me = text(
        cx.client.get(As::Cookie(&other), "/api/v2/me")?.expect(200)?.json()?,
        "id",
    )?;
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
    for base in ["/api/v2", "/api/v2/display"] {
        let who = if base == "/api/v2" {
            other.clone()
        } else {
            cx.state.get("covers-tv").context("no TV paired")?
        };
        cx.client
            .get(As::Cookie(&who), &cover_path(base, cx.book))?
            .expect(200)?;
    }
    cx.client
        .delete(cx.reader(), &format!("/api/v2/loans/{loan}"))?
        .expect(204)?;
    refused(
        &cx.client.get(As::Cookie(&other), &cover_path("/api/v2", cx.book))?,
        404,
        "book_not_found",
    )?;
    wall_is(cx, OPENED.len() + 2)?;
    Ok(())
}

fn wall_setting(cx: &Context<'_>, on: bool) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    let settings = "/api/v2/admin/settings";
    let changed = send(
        cx,
        Method::PUT,
        As::Cookie(&owner),
        settings,
        &json!({"signInCovers": on}),
    )?
    .expect(200)?;
    ensure!(
        *changed.json()?.at("signInCovers") == Value::Bool(on),
        "{}",
        changed.json()?
    );
    Ok(())
}

fn switched(cx: &Context<'_>) -> anyhow::Result<()> {
    let other = browser(cx)?;
    let books = shelf(cx, As::Cookie(&other))?;
    let before = OPENED.len() + 2;
    wall_setting(cx, false)?;
    let off = cx.client.get(As::Nobody, WALL)?.expect(200)?;
    ensure!(listed(&off)?.is_empty(), "{}", off.json()?);
    let keyed = cx
        .client
        .send(Method::GET, As::Nobody, WALL, None, &[NOT_A_KEY])?
        .expect(200)?;
    ensure!(off.json()? == keyed.json()?, "{} vs {}", off.json()?, keyed.json()?);
    counted(cx, before)?;
    refused(&cx.client.get(As::Nobody, &format!("{WALL}/0"))?, 404, "book_not_found")?;
    refused(
        &cx.client
            .send(Method::GET, As::Nobody, &format!("{WALL}/0"), None, &[NOT_A_KEY])?,
        404,
        "book_not_found",
    )?;
    let amber = cover_path("/api/v2", book(&books, "Amber Road 1")?);
    cx.client.get(As::Cookie(&other), &amber)?.expect(200)?;
    cx.client
        .send(Method::GET, As::Cookie(&other), &amber, None, &[NOT_A_KEY])?
        .expect(200)?;
    wall_setting(cx, true)?;
    wall_is(cx, before)?;
    cx.client.get(As::Cookie(&other), &amber)?.expect(200)?;
    wall_is(cx, before + 1)?;
    Ok(())
}

fn full(cx: &Context<'_>) -> anyhow::Result<()> {
    let other = browser(cx)?;
    let books = shelf(cx, As::Cookie(&other))?;
    let mut filled = listed(&cx.client.get(As::Nobody, WALL)?.expect(200)?)?.len();
    for id in books.values() {
        if filled == 24 {
            break;
        }
        cx.client.get(As::Cookie(&other), &cover_path("/api/v2", id))?;
        let now = listed(&cx.client.get(As::Nobody, WALL)?.expect(200)?)?.len();
        ensure!(
            now == filled || now == filled + 1,
            "the wall went from {filled} to {now}"
        );
        filled = now;
    }
    wall_is(cx, 24)?;
    let mut more = 0;
    for id in books.values().rev().take(12) {
        if cx.client.get(As::Cookie(&other), &cover_path("/api/v2", id))?.status == 200 {
            more += 1;
        }
    }
    ensure!(more > 0, "no cover served once the wall was full");
    wall_is(cx, 24)?;
    refused(
        &cx.client.get(As::Nobody, &format!("{WALL}/24"))?,
        404,
        "book_not_found",
    )?;
    let id = cx.state.get("covers-tv-id").context("no TV paired")?;
    cx.client
        .delete(As::Cookie(&other), &format!("/api/v2/devices/{id}"))?
        .expect(204)?;
    Ok(())
}
