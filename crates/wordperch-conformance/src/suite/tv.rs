//! A reader's phone and their paired TV (Kotlin `DisplayRoutes.kt`, `DisplayReader.kt`, `DisplayRemote.kt`): the word
//! the phone puts on the TV, its numbered moves with their receipts, a shared reading taking the TV, the TV's reports
//! of what it shows, and the phone's requests as its remote. Each refusal is asked in the order the server checks.
//!
//! The TV is the one [`super::stored`] paired; the last scenario removes it.

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::settings::body_refusals;
use super::{Context, Scenario, refused, text};
use crate::client::{As, Reply};

const MISSING: &str = "00000000-0000-4000-8000-000000000000";
const FIRST_MOVE: &str = "11111111-1111-4111-8111-111111111111";
const SECOND_MOVE: &str = "22222222-2222-4222-8222-222222222222";
const UNKNOWN_TV: &str = "wordperch-display=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a phone puts a word on its TV and moves it",
            run: word,
        },
        Scenario {
            name: "a shared reading takes the TV from the word",
            run: shared,
        },
        Scenario {
            name: "a TV reports what it shows and takes the phone's requests",
            run: remote,
        },
    ]
}

fn tv(cx: &Context<'_>) -> anyhow::Result<(String, String)> {
    Ok((
        cx.state.get("word-tv").context("no TV paired")?,
        cx.state.get("word-tv-id").context("no TV paired")?,
    ))
}

fn put(cx: &Context<'_>, who: As<'_>, path: &str, body: &Value) -> anyhow::Result<Reply> {
    cx.client.put(who, path, body)
}

/// `body` with `key` set to `value`.
fn with(body: &Value, key: &str, value: Value) -> Value {
    let mut out = body.clone();
    out[key] = value;
    out
}

fn word(cx: &Context<'_>) -> anyhow::Result<()> {
    let (tv, device) = tv(cx)?;
    let (edition, href) = cx.chapter()?;
    let reading = "/api/v2/display/reading";
    cx.client.get(As::Cookie(&tv), reading)?.expect(204)?;
    for who in [
        As::Nobody,
        As::Cookie("wordperch-display=forged"),
        As::Cookie(UNKNOWN_TV),
    ] {
        refused(&cx.client.get(who, reading)?, 401, "sign_in_required")?;
    }
    let share = format!("/api/v2/editions/{edition}/display");
    let elsewhere = format!("/api/v2/editions/{MISSING}/display");
    body_refusals(cx, cx.reader(), &Method::POST, &share, 2048, "invalid_display_request")?;
    let good = json!({"deviceId": device, "href": href, "offset": 0});
    for bad in [
        with(&good, "deviceId", json!("NOT-A-TV")),
        with(&good, "href", json!("")),
        with(&good, "href", json!("h".repeat(1025))),
    ] {
        refused(
            &cx.client.post(cx.reader(), &share, &bad)?,
            422,
            "invalid_display_request",
        )?;
    }
    refused(&cx.client.post(As::Nobody, &share, &good)?, 401, "sign_in_required")?;
    refused(&cx.client.post(cx.reader(), &elsewhere, &good)?, 404, "book_not_found")?;
    let stranger = with(&good, "deviceId", json!(MISSING));
    refused(
        &cx.client.post(cx.reader(), &share, &stranger)?,
        404,
        "display_not_found",
    )?;
    for bad in [
        with(&good, "offset", json!(10_000_000)),
        with(&good, "offset", json!(-1)),
        with(&good, "href", json!("nowhere.xhtml")),
    ] {
        refused(&cx.client.post(cx.reader(), &share, &bad)?, 422, "invalid_anchor")?;
    }
    let first = cx.client.post(cx.reader(), &share, &good)?.expect(200)?;
    ensure!(first.json()?["revision"] == 1, "the first revision: {}", first.json()?);
    let epoch = text(first.json()?, "epoch")?;
    let shown = cx.client.get(As::Cookie(&tv), reading)?.expect(200)?;
    ensure!(
        shown.json()?["revision"] == 1 && shown.json()?["word"].is_string() && shown.json()?["title"].is_string(),
        "the TV's word: {}",
        shown.json()?
    );
    moves(cx, &share, &elsewhere, &device, &epoch, &href)?;
    let shown = cx.client.get(As::Cookie(&tv), reading)?.expect(200)?;
    ensure!(shown.json()?["revision"] == 2, "the moved word: {}", shown.json()?);
    Ok(())
}

/// The phone's moves of the word, each refusal in the server's order, then a move, its replay and its conflicts.
fn moves(cx: &Context<'_>, path: &str, elsewhere: &str, device: &str, epoch: &str, href: &str) -> anyhow::Result<()> {
    body_refusals(cx, cx.reader(), &Method::PUT, path, 2048, "invalid_display_request")?;
    let step = json!({"deviceId": device, "epoch": epoch, "revision": 1, "operationId": FIRST_MOVE,
        "href": href, "offset": 4});
    for bad in [
        with(&step, "epoch", json!("not-an-epoch")),
        with(&step, "operationId", json!("NOT-AN-OPERATION")),
        with(&step, "revision", json!(0)),
        with(&step, "href", json!("")),
    ] {
        refused(&put(cx, cx.reader(), path, &bad)?, 422, "invalid_display_request")?;
    }
    refused(&put(cx, As::Nobody, path, &step)?, 401, "sign_in_required")?;
    refused(&put(cx, cx.reader(), elsewhere, &step)?, 404, "book_not_found")?;
    let lapsed = with(&step, "epoch", json!(MISSING));
    refused(&put(cx, cx.reader(), path, &lapsed)?, 409, "display_command_expired")?;
    let moved = put(cx, cx.reader(), path, &step)?.expect(200)?;
    ensure!(
        moved.json()? == &json!({"epoch": epoch, "revision": 2}),
        "the move: {}",
        moved.json()?
    );
    // The same move again is answered as it was; the same operation with another place is refused.
    let again = put(cx, cx.reader(), path, &step)?.expect(200)?;
    ensure!(again.json()?["revision"] == 2, "the replay: {}", again.json()?);
    let reused = with(&step, "offset", json!(5));
    refused(&put(cx, cx.reader(), path, &reused)?, 409, "display_command_conflict")?;
    let behind = with(&step, "operationId", json!(SECOND_MOVE));
    refused(&put(cx, cx.reader(), path, &behind)?, 409, "display_command_conflict")?;
    let nowhere = with(&with(&behind, "revision", json!(2)), "offset", json!(10_000_000));
    refused(&put(cx, cx.reader(), path, &nowhere)?, 422, "invalid_anchor")
}

fn shared(cx: &Context<'_>) -> anyhow::Result<()> {
    let (tv, device) = tv(cx)?;
    let (edition, href) = cx.chapter()?;
    let session = format!("/api/v2/editions/{edition}/shared-reading");
    let start = json!({"deviceId": device, "href": href, "offset": 0, "wpm": 250});
    cx.client.post(cx.reader(), &session, &start)?.expect(200)?;
    // Starting a shared reading takes the TV: the word is gone and can't come back while it lasts.
    cx.client.get(As::Cookie(&tv), "/api/v2/display/reading")?.expect(204)?;
    let share = format!("/api/v2/editions/{edition}/display");
    let good = json!({"deviceId": device, "href": href, "offset": 0});
    refused(&cx.client.post(cx.reader(), &share, &good)?, 409, "shared_writer_busy")?;
    cx.client.delete(cx.reader(), &session)?.expect(204)?;
    let again = cx.client.post(cx.reader(), &share, &good)?.expect(200)?;
    ensure!(again.json()?["revision"] == 1, "a new word: {}", again.json()?);
    cx.client.get(As::Cookie(&tv), "/api/v2/display/reading")?.expect(200)?;
    Ok(())
}

fn remote(cx: &Context<'_>) -> anyhow::Result<()> {
    let (tv, device) = tv(cx)?;
    let (edition, href) = cx.chapter()?;
    let requests = format!("/api/v2/devices/{device}/commands");
    let book = format!("open:{}", cx.book);
    // A TV that hasn't reported yet is off: nothing can be sent to it.
    refused(
        &cx.client.post(cx.reader(), &requests, &json!({"action": book}))?,
        409,
        "display_not_on",
    )?;
    refused(
        &cx.client.post(cx.reader(), &requests, &json!({"action": "pause"}))?,
        409,
        "display_not_reading",
    )?;
    reports(cx, &tv, &edition, &href)?;
    asks(cx, &requests)?;
    let shown = json!({"mode": "pages", "bookId": cx.book, "editionId": edition, "title": "  The \t Lantern ",
        "chapter": "One", "href": href, "offset": 3, "playing": false});
    let now = "/api/v2/display/now";
    cx.client
        .post(cx.reader(), &requests, &json!({"action": book}))?
        .expect(202)?;
    let taken = put(cx, As::Cookie(&tv), now, &shown)?.expect(200)?;
    ensure!(
        actions(&taken)? == [book.as_str()],
        "the TV's requests: {}",
        taken.json()?
    );
    for action in ["pause", "next"] {
        cx.client
            .post(cx.reader(), &requests, &json!({"action": action}))?
            .expect(202)?;
    }
    let taken = put(cx, As::Cookie(&tv), now, &with(&shown, "playing", json!(true)))?.expect(200)?;
    ensure!(actions(&taken)? == ["pause", "next"], "in order: {}", taken.json()?);
    // Each request is taken once.
    let none = put(cx, As::Cookie(&tv), now, &shown)?.expect(200)?;
    ensure!(actions(&none)?.is_empty(), "taken twice: {}", none.json()?);
    let seen = cx
        .client
        .get(cx.reader(), &format!("/api/v2/devices/{device}/now"))?
        .expect(200)?;
    ensure!(
        seen.json()?["live"] == true && seen.json()?["title"] == "The Lantern" && seen.json()?["mode"] == "pages",
        "the phone's view: {}",
        seen.json()?
    );
    put(cx, As::Cookie(&tv), now, &json!({"mode": "home", "title": "ignored"}))?.expect(200)?;
    cx.client
        .delete(cx.reader(), &format!("/api/v2/devices/{device}"))?
        .expect(204)?;
    Ok(())
}

fn actions(reply: &Reply) -> anyhow::Result<Vec<&str>> {
    reply.json()?["commands"]
        .as_array()
        .context("no commands")?
        .iter()
        .map(|c| c["action"].as_str().context("a command without an action"))
        .collect()
}

/// The TV's reports, each refusal in the server's order, then it reports Home.
fn reports(cx: &Context<'_>, tv: &str, edition: &str, href: &str) -> anyhow::Result<()> {
    let now = "/api/v2/display/now";
    body_refusals(cx, As::Cookie(tv), &Method::PUT, now, 2048, "invalid_display_request")?;
    let home = json!({"mode": "home"});
    for who in [
        As::Nobody,
        As::Cookie("wordperch-display=forged"),
        As::Cookie(UNKNOWN_TV),
    ] {
        refused(&put(cx, who, now, &home)?, 401, "sign_in_required")?;
    }
    let reading = json!({"mode": "focus", "bookId": cx.book, "editionId": edition, "href": href, "offset": 0});
    // The book a report names is checked before the report itself.
    let unknown = json!({"mode": "skim", "bookId": MISSING});
    refused(&put(cx, As::Cookie(tv), now, &unknown)?, 404, "book_not_found")?;
    for bad in [
        json!({"mode": "skim"}),
        json!({"mode": "pages"}),
        with(&reading, "offset", json!(-1)),
        with(&reading, "editionId", json!("e".repeat(65))),
        with(&reading, "href", json!("h".repeat(1025))),
    ] {
        refused(&put(cx, As::Cookie(tv), now, &bad)?, 422, "invalid_display_request")?;
    }
    let lost = with(&reading, "href", json!("nowhere.xhtml"));
    refused(&put(cx, As::Cookie(tv), now, &lost)?, 422, "invalid_anchor")?;
    let empty = put(cx, As::Cookie(tv), now, &home)?.expect(200)?;
    ensure!(
        empty.json()? == &json!({"commands": []}),
        "no requests: {}",
        empty.json()?
    );
    Ok(())
}

/// The phone's requests to a TV on Home, each refusal in the server's order.
fn asks(cx: &Context<'_>, path: &str) -> anyhow::Result<()> {
    body_refusals(cx, cx.reader(), &Method::POST, path, 2048, "invalid_display_request")?;
    let pause = json!({"action": "pause"});
    refused(
        &cx.client
            .post(cx.reader(), "/api/v2/devices/NOT-A-TV/commands", &pause)?,
        422,
        "invalid_display_request",
    )?;
    refused(&cx.client.post(As::Nobody, path, &pause)?, 401, "sign_in_required")?;
    let stranger = format!("/api/v2/devices/{MISSING}/commands");
    refused(
        &cx.client.post(cx.reader(), &stranger, &pause)?,
        404,
        "display_not_found",
    )?;
    for action in ["skim", "open:nope", ""] {
        refused(
            &cx.client.post(cx.reader(), path, &json!({"action": action}))?,
            422,
            "invalid_display_request",
        )?;
    }
    let elsewhere = json!({"action": format!("open:{MISSING}")});
    refused(&cx.client.post(cx.reader(), path, &elsewhere)?, 404, "book_not_found")?;
    // On Home there is nothing to pause.
    refused(&cx.client.post(cx.reader(), path, &pause)?, 409, "display_not_reading")
}
