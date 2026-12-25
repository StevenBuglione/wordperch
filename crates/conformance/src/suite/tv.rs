use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::settings::body_refusals;
use super::{Context, Scenario, refused, text};
use crate::client::{As, Reply};
use crate::json::Lookup as _;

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
        Scenario {
            name: "a phone and its TV wait for each other",
            run: waits,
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

fn with(body: &Value, key: &str, value: Value) -> Value {
    let mut out = body.clone();
    if let Some(fields) = out.as_object_mut() {
        fields.insert(key.to_owned(), value);
    }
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
    ensure!(
        first.json()?.at("revision") == 1,
        "the first revision: {}",
        first.json()?
    );
    let epoch = text(first.json()?, "epoch")?;
    let shown = cx.client.get(As::Cookie(&tv), reading)?.expect(200)?;
    ensure!(
        shown.json()?.at("revision") == 1
            && shown.json()?.at("word").is_string()
            && shown.json()?.at("title").is_string(),
        "the TV's word: {}",
        shown.json()?
    );
    moves(cx, &share, &elsewhere, &device, &epoch, &href)?;
    let shown = cx.client.get(As::Cookie(&tv), reading)?.expect(200)?;
    ensure!(shown.json()?.at("revision") == 2, "the moved word: {}", shown.json()?);
    Ok(())
}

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
    let again = put(cx, cx.reader(), path, &step)?.expect(200)?;
    ensure!(again.json()?.at("revision") == 2, "the replay: {}", again.json()?);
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
    cx.client.get(As::Cookie(&tv), "/api/v2/display/reading")?.expect(204)?;
    let share = format!("/api/v2/editions/{edition}/display");
    let good = json!({"deviceId": device, "href": href, "offset": 0});
    refused(&cx.client.post(cx.reader(), &share, &good)?, 409, "shared_writer_busy")?;
    cx.client.delete(cx.reader(), &session)?.expect(204)?;
    let again = cx.client.post(cx.reader(), &share, &good)?.expect(200)?;
    ensure!(again.json()?.at("revision") == 1, "a new word: {}", again.json()?);
    cx.client.get(As::Cookie(&tv), "/api/v2/display/reading")?.expect(200)?;
    Ok(())
}

fn remote(cx: &Context<'_>) -> anyhow::Result<()> {
    let (tv, device) = tv(cx)?;
    let (edition, href) = cx.chapter()?;
    let requests = format!("/api/v2/devices/{device}/commands");
    let book = format!("open:{}", cx.book);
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
    let none = put(cx, As::Cookie(&tv), now, &shown)?.expect(200)?;
    ensure!(actions(&none)?.is_empty(), "taken twice: {}", none.json()?);
    let seen = cx
        .client
        .get(cx.reader(), &format!("/api/v2/devices/{device}/now"))?
        .expect(200)?;
    ensure!(
        seen.json()?.at("live") == true
            && seen.json()?.at("title") == "The Lantern"
            && seen.json()?.at("mode") == "pages",
        "the phone's view: {}",
        seen.json()?
    );
    put(cx, As::Cookie(&tv), now, &json!({"mode": "home", "title": "ignored"}))?.expect(200)?;
    cx.client
        .delete(cx.reader(), &format!("/api/v2/devices/{device}"))?
        .expect(204)?;
    Ok(())
}

fn waits(cx: &Context<'_>) -> anyhow::Result<()> {
    let (tv, device) = tv(cx)?;
    let (edition, href) = cx.chapter()?;
    let (state, commands) = ("/api/v2/display/state", "/api/v2/display/commands");
    let (screens, requests) = ("/api/v2/devices/now", format!("/api/v2/devices/{device}/commands"));
    body_refusals(
        cx,
        As::Cookie(&tv),
        &Method::PUT,
        state,
        16_384,
        "invalid_display_request",
    )?;
    refused(&cx.client.get(As::Nobody, commands)?, 401, "sign_in_required")?;
    refused(&cx.client.get(As::Nobody, screens)?, 401, "sign_in_required")?;
    for path in [commands, screens] {
        let who = if path == screens { cx.reader() } else { As::Cookie(&tv) };
        refused(
            &cx.client.get(who, &format!("{path}?wait=soon"))?,
            422,
            "invalid_display_request",
        )?;
    }
    let shown = json!({"mode": "focus", "bookId": cx.book, "editionId": edition, "title": "The Lantern",
        "chapter": "The Quay", "section": 0, "href": href, "offset": 3, "playing": true, "speed": 300,
        "slowest": 100, "fastest": 900, "saved": false, "can": ["open", "speed", "text"],
        "field": {"id": "search-1", "label": "Search", "text": "lan"}});
    put(cx, As::Cookie(&tv), state, &shown)?.expect(204)?;
    let seen = cx.client.get(cx.reader(), screens)?.expect(200)?;
    let all = seen.json()?.at("devices").as_array().context("no devices")?;
    let ours = all
        .iter()
        .find(|tv| tv.at("deviceId") == device.as_str())
        .context("the TV is missing")?;
    ensure!(
        ours.at("chapter") == "The Quay" && ours.at("speed") == 300 && ours.at("live") == true,
        "the phone's view: {ours}"
    );
    let asks = |action: &str| cx.client.post(cx.reader(), &requests, &json!({"action": action}));
    refused(&asks("size:up")?, 409, "display_cannot")?;
    refused(&asks("text:note-1:hello")?, 409, "display_field_closed")?;
    asks("speed:350")?.expect(202)?;
    asks("text:search-1:lantern")?.expect(202)?;
    let taken = cx
        .client
        .get(As::Cookie(&tv), &format!("{commands}?wait=1"))?
        .expect(200)?;
    ensure!(
        actions(&taken)? == ["speed:350", "text:search-1:lantern"],
        "the TV's requests: {}",
        taken.json()?
    );
    let last = taken.json()?.at("commands").at(1).at("id");
    let last = last.as_str().context("a request without an id")?;
    let none = cx
        .client
        .get(As::Cookie(&tv), &format!("{commands}?after={last}&wait=1"))?
        .expect(200)?;
    ensure!(actions(&none)?.is_empty(), "carried out twice: {}", none.json()?);
    cx.client.delete(As::Cookie(&tv), state)?.expect(204)?;
    refused(&asks("pause")?, 409, "display_not_reading")?;
    cx.client
        .delete(cx.reader(), &format!("/api/v2/devices/{device}"))?
        .expect(204)?;
    refused(&cx.client.get(As::Cookie(&tv), commands)?, 401, "sign_in_required")
}

fn actions(reply: &Reply) -> anyhow::Result<Vec<&str>> {
    reply
        .json()?
        .at("commands")
        .as_array()
        .context("no commands")?
        .iter()
        .map(|c| c.at("action").as_str().context("a command without an action"))
        .collect()
}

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

fn asks(cx: &Context<'_>, path: &str) -> anyhow::Result<()> {
    body_refusals(cx, cx.reader(), &Method::POST, path, 16_384, "invalid_display_request")?;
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
    refused(&cx.client.post(cx.reader(), path, &pause)?, 409, "display_not_reading")
}
