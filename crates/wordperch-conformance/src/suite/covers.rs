//! A book's cover and the sign-in wall: covers as the reader and their paired TV see them, each refusal in the
//! server's order, then the wall filling with the covers readers open, whichever server served them, and the owner
//! turning it off and on.
//!
//! The Archive reader opens the covers: the Kavita stand-in gives some of the Archive's one-book series a JPEG, a GIF,
//! a WebP with a parameter on its type, an image of exactly 2 MiB, and covers Kavita lacks (404), refuses (403),
//! serves as SVG, oversized or empty, or fails on (500); every other cover is a small synthetic PNG named after its
//! book. A cover's bytes are compared whole (length and hash) between the servers, and so are the wall's.
//!
//! **Both servers see one wall.** A request with an `Authorization` header that isn't an API key goes to Kotlin, which
//! ignores the header: Kotlin then answers the wall, and serves a cover that the front door puts on the wall. So does
//! a borrowed book's cover. Admin's count of the wall's covers is Kotlin's alone, and must match what the wall lists
//! at once.

use std::collections::BTreeMap;

use anyhow::{Context as _, bail, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::annotations::{pair_tv, signed_out};
use super::settings::send;
use super::{Context, Scenario, refused, text};
use crate::client::{As, Reply};

const MISSING: &str = "00000000-0000-4000-8000-000000000000";
const WALL: &str = "/api/v2/showcase";
/// What makes the front door pass a request to Kotlin, which ignores it: an `Authorization` that is no API key.
const KOTLIN: (&str, &str) = ("Authorization", "Bearer for-kotlin");

/// The Archive's books the scenarios open, by title, with what the stand-in serves for each.
const OPENED: [(&str, &str); 5] = [
    ("Copper Hill", "image/jpeg"),
    ("Salt and Cedar", "image/gif"),
    ("Winter Quay", "image/webp"),
    ("Blue Hour", "image/png"),
    ("Harbour Lights 1", "image/png"),
];
/// Covers Kavita lacks, refuses, or serves as something the server won't pass on.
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
            name: "covers Kotlin serves go on the wall too",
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

/// The reader who browses the Archive.
fn browser(cx: &Context<'_>) -> anyhow::Result<String> {
    cx.state
        .get("other")
        .context("the admission scenario admitted no second reader")
}

/// Every book on the Archive reader's shelf, by title, through its cursors.
fn shelf(cx: &Context<'_>, who: As<'_>) -> anyhow::Result<BTreeMap<String, String>> {
    let mut books = BTreeMap::new();
    let mut path = "/api/v2/books".to_owned();
    for _ in 0..10 {
        let page = cx.client.get(who, &path)?.expect(200)?;
        for book in page.json()?["books"].as_array().context("no books")? {
            books.insert(text(book, "title")?, text(book, "id")?);
        }
        match page.json()?["nextCursor"].as_str() {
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

/// The wall's covers, as `showcase/<slot>`.
fn listed(reply: &Reply) -> anyhow::Result<Vec<String>> {
    reply.json()?["covers"]
        .as_array()
        .context("the wall lists no covers")?
        .iter()
        .map(|c| c.as_str().map(str::to_owned).context("a cover isn't text"))
        .collect()
}

/// The wall as Rust and Kotlin list it: the same covers, which are `expected` slots.
fn wall_is(cx: &Context<'_>, expected: usize) -> anyhow::Result<Vec<String>> {
    let rust = cx.client.get(As::Nobody, WALL)?.expect(200)?;
    let kotlin = cx
        .client
        .send(Method::GET, As::Nobody, WALL, None, &[KOTLIN])?
        .expect(200)?;
    ensure!(rust.json()? == kotlin.json()?, "{} vs {}", rust.json()?, kotlin.json()?);
    ensure!(
        rust.header_values("cache-control") == ["no-store"],
        "{:?}",
        rust.header_values("cache-control")
    );
    let covers = listed(&rust)?;
    let slots: Vec<String> = (0..expected).map(|n| format!("showcase/{n}")).collect();
    ensure!(covers == slots, "the wall lists {covers:?}, not {expected} slots");
    counted(cx, expected)?;
    Ok(covers)
}

/// Admin's count of the wall's covers, which only Kotlin answers, asked once, unrecorded (the overview's uptime
/// differs between servers): Kotlin reads the wall's files on every request, whoever wrote them. It counts the slots
/// filled, also while the owner has the wall turned off.
fn counted(cx: &Context<'_>, expected: usize) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    cx.client
        .wait_for(As::Cookie(&owner), "/api/v2/admin/overview", 0, |r| {
            r.body
                .as_ref()
                .is_some_and(|b| b["signInCovers"].as_u64() == u64::try_from(expected).ok())
        })
        .with_context(|| format!("Admin doesn't count {expected} covers on the wall"))
}

fn empty_wall(cx: &Context<'_>) -> anyhow::Result<()> {
    let wall = cx.client.get(As::Nobody, WALL)?.expect(200)?;
    ensure!(wall.json()?["name"].is_string(), "{}", wall.json()?);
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

/// A cover's path for the reader or a TV.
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
    for (who, base) in [(As::Cookie(&other), "/api/v2"), (As::Cookie(&tv), "/api/v2/display")] {
        let first = book(&books, OPENED[0].0)?;
        signed_out(cx, &Method::GET, &cover_path(base, first), None)?;
        refused(&cx.client.get(who, &cover_path(base, MISSING))?, 404, "book_not_found")?;
        // The first reader's book is in a library this reader may not see.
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
        // A cover carries no validator, so a conditional request gets the whole cover again.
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
    // The slots fill in the order the covers were first opened, each with the cover's own bytes and type.
    for ((title, kind), slot) in OPENED.into_iter().zip(&covers) {
        let cover = cx
            .client
            .get(As::Cookie(&other), &cover_path("/api/v2", book(&books, title)?))?
            .expect(200)?;
        let path = format!("/api/v2/{slot}");
        let rust = cx.client.get(As::Nobody, &path)?.expect(200)?;
        let kotlin = cx
            .client
            .send(Method::GET, As::Nobody, &path, None, &[KOTLIN])?
            .expect(200)?;
        for shown in [&rust, &kotlin] {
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
    // Opening the same covers again, as the reader or the TV did, takes no slot.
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
    // Kotlin serves this cover; the front door keeps it on the wall.
    let path = cover_path("/api/v2", book(&books, "Harbour Lights 2")?);
    let served = cx
        .client
        .send(Method::GET, As::Cookie(&other), &path, None, &[KOTLIN])?
        .expect(200)?;
    let covers = wall_is(cx, OPENED.len() + 1)?;
    let last = format!("/api/v2/{}", covers.last().context("an empty wall")?);
    ensure!(cx.client.get(As::Nobody, &last)?.expect(200)?.raw == served.raw);
    // A borrowed book's cover is read through the lender's access, in Kotlin.
    let me = text(
        cx.client.get(As::Cookie(&other), "/api/v2/me")?.expect(200)?.json()?,
        "id",
    )?;
    let loans = format!("/api/v2/books/{}/loans", cx.book);
    let made = send(cx, Method::POST, cx.reader(), &loans, &json!({"borrower": me}))?.expect(201)?;
    let loan = made.json()?["lent"][0]["id"].as_str().context("no loan")?.to_owned();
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

/// The owner's wall setting.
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
        changed.json()?["signInCovers"] == Value::Bool(on),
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
    let kotlin = cx
        .client
        .send(Method::GET, As::Nobody, WALL, None, &[KOTLIN])?
        .expect(200)?;
    ensure!(off.json()? == kotlin.json()?, "{} vs {}", off.json()?, kotlin.json()?);
    counted(cx, before)?;
    refused(&cx.client.get(As::Nobody, &format!("{WALL}/0"))?, 404, "book_not_found")?;
    refused(
        &cx.client
            .send(Method::GET, As::Nobody, &format!("{WALL}/0"), None, &[KOTLIN])?,
        404,
        "book_not_found",
    )?;
    // A cover opened while the wall is off isn't kept, by either server.
    let amber = cover_path("/api/v2", book(&books, "Amber Road 1")?);
    cx.client.get(As::Cookie(&other), &amber)?.expect(200)?;
    cx.client
        .send(Method::GET, As::Cookie(&other), &amber, None, &[KOTLIN])?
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
    // A full wall keeps its covers; the next book's cover is still served.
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
