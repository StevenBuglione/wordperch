//! The reader's no-model Intelligence (#268, M8 slice 1): X-Ray's index, the chapter debrief and the recap scopes,
//! for the reader and their paired TV; the search of saved study notes; the assistant's rule-based turns; and
//! clearing the ask history.
//!
//! The reader has confirmed the whole of the book's one chapter, where Mara and Jory are named, and has one highlight
//! on it. `tests/integration/serve.py` seeds the rest (`assistant_rows`): the study notes' search index, with entries
//! for a note past what they've read, one that is gone and one under another edition; questions and model runs to
//! clear; and the assistant's turns: a choice that expired, one answered and a reply kept for `seeded-operation`.

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::annotations::{pair_tv, signed_out};
use super::{Context, Scenario, coded, refused, text};
use crate::client::{As, NO_ORIGIN, Reply};

const MISSING: &str = "00000000-0000-4000-8000-000000000000";
const TURNS: &str = "/api/v2/assistant/turns";

fn seeded(n: u8) -> String {
    format!("5eed6000-0000-4000-8000-0000000000{n:02}")
}

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "X-Ray, the debrief and the recap read what was read",
            run: reading_aids,
        },
        Scenario {
            name: "a paired TV reads X-Ray, the debrief and the recap",
            run: reading_aids_on_tv,
        },
        Scenario {
            name: "study notes are searched within what was read",
            run: search_notes,
        },
        Scenario {
            name: "notes search looks for the words FTS5 reads as its own syntax",
            run: search_operator_words,
        },
        Scenario {
            name: "the assistant's turns choose, pace and look up",
            run: turns,
        },
        Scenario {
            name: "the assistant's turns refuse what they can't take",
            run: turn_refusals,
        },
        Scenario {
            name: "the assistant's turns need Intelligence",
            run: turn_permission,
        },
        Scenario {
            name: "the ask history is cleared",
            run: clear_history,
        },
    ]
}

/// The reading aids of `book`, under `/api/v2` or `/api/v2/display`.
fn aids(base: &str, book: &str) -> [String; 3] {
    [
        format!("{base}/books/{book}/xray"),
        format!("{base}/books/{book}/debrief?chapter=1"),
        format!("{base}/books/{book}/recap-scopes"),
    ]
}

fn reading_aids(cx: &Context<'_>) -> anyhow::Result<()> {
    let (_, href) = cx.chapter()?;
    read_aids(cx, cx.reader(), "/api/v2", &href)?;
    for path in aids("/api/v2", cx.book) {
        signed_out(cx, &Method::GET, &path, None)?;
        refused(
            &cx.client.get(As::Cookie(&cx.owner_cookie()), &path)?,
            401,
            "sign_in_required",
        )?;
    }
    for path in aids("/api/v2", MISSING) {
        refused(&cx.client.get(cx.reader(), &path)?, 404, "book_not_found")?;
    }
    Ok(())
}

fn reading_aids_on_tv(cx: &Context<'_>) -> anyhow::Result<()> {
    let (_, href) = cx.chapter()?;
    pair_tv(cx, cx.reader(), "assistant-tv", "assistant-tv-id")?;
    let tv = cx.state.get("assistant-tv").context("no TV paired")?;
    read_aids(cx, As::Cookie(&tv), "/api/v2/display", &href)?;
    for path in aids("/api/v2/display", cx.book) {
        signed_out(cx, &Method::GET, &path, None)?;
        // A reader's cookie is not a TV's.
        refused(&cx.client.get(cx.reader(), &path)?, 401, "sign_in_required")?;
    }
    for path in aids("/api/v2/display", MISSING) {
        refused(&cx.client.get(As::Cookie(&tv), &path)?, 404, "book_not_found")?;
    }
    let id = cx.state.get("assistant-tv-id").context("no TV paired")?;
    cx.client
        .delete(cx.reader(), &format!("/api/v2/devices/{id}"))?
        .expect(204)?;
    refused(
        &cx.client.get(As::Cookie(&tv), &aids("/api/v2/display", cx.book)[0])?,
        401,
        "sign_in_required",
    )
}

/// X-Ray in each scope, the debrief of each chapter asked, and the recap, as `who` reads them.
fn read_aids(cx: &Context<'_>, who: As<'_>, base: &str, href: &str) -> anyhow::Result<()> {
    let book = format!("{base}/books/{}", cx.book);
    let index = cx.client.get(who, &format!("{book}/xray"))?.expect(200)?;
    ensure!(
        index.json()?["entries"]
            .as_array()
            .is_some_and(|e| e.iter().any(|e| e["name"] == "Mara")),
        "the book's X-Ray: {}",
        index.json()?
    );
    for query in [
        format!("scope=chapter&href={href}"),
        format!("scope=page&href={href}&from=0&to=12000"),
        format!("scope=page&href={href}&from=x&to=40"),
        "scope=chapter&href=elsewhere.xhtml".to_owned(),
        "scope=book&from=1".to_owned(),
        "scope=page".to_owned(),
        "scope=chapter".to_owned(),
    ] {
        cx.client.get(who, &format!("{book}/xray?{query}"))?.expect(200)?;
    }
    let long = "a".repeat(513);
    for query in ["scope=nope", "scope=", "scope=Book", &format!("href={long}")] {
        refused(
            &cx.client.get(who, &format!("{book}/xray?{query}"))?,
            422,
            "invalid_xray",
        )?;
    }
    let first = cx.client.get(who, &format!("{book}/debrief?chapter=1"))?.expect(200)?;
    ensure!(
        first.json()?["moments"].as_array().is_some_and(|m| !m.is_empty()),
        "the first chapter's debrief: {}",
        first.json()?
    );
    cx.client.get(who, &format!("{book}/debrief?chapter=2"))?.expect(200)?;
    cx.client
        .get(who, &format!("{book}/debrief?chapter=%2B1"))?
        .expect(200)?;
    for chapter in ["0", "2001", "x", "", "99999999999"] {
        refused(
            &cx.client.get(who, &format!("{book}/debrief?chapter={chapter}"))?,
            422,
            "invalid_xray",
        )?;
    }
    refused(&cx.client.get(who, &format!("{book}/debrief"))?, 422, "invalid_xray")?;
    let recap = cx.client.get(who, &format!("{book}/recap-scopes"))?.expect(200)?;
    ensure!(recap.json()?["upTo"] == 1, "the recap: {}", recap.json()?);
    Ok(())
}

fn search(cx: &Context<'_>, query: &str) -> anyhow::Result<Reply> {
    cx.client.get(cx.reader(), &format!("/api/v2/notes/search?q={query}"))
}

fn search_notes(cx: &Context<'_>) -> anyhow::Result<()> {
    let found = search(cx, "lantern")?.expect(200)?;
    let hits = found.json()?.as_array().context("no hits")?;
    ensure!(
        hits.len() >= 2 && hits.iter().all(|h| h["noteId"] != seeded(1).as_str()),
        "the lantern notes: {}",
        found.json()?
    );
    for query in [
        "lamp%20night",
        "LANTERN+stay",
        "zz",
        "",
        "+a+",
        "%C3%A9t%C3%A9",
        "lantern+lantern",
        "or",
        "not",
        "and+lantern",
        "%22lantern%22",
        "lantern%2A",
        "%28lantern%29",
    ] {
        search(cx, query)?.expect(200)?;
    }
    cx.client.get(cx.reader(), "/api/v2/notes/search")?.expect(200)?;
    let long = "a".repeat(201);
    refused(&search(cx, &long)?, 422, "invalid_assistant_turn")?;
    // Spaces around a query don't count toward its length.
    search(cx, &format!("++{}++", "a".repeat(200)))?.expect(200)?;
    signed_out(cx, &Method::GET, "/api/v2/notes/search?q=lantern", None)?;
    refused(
        &cx.client
            .get(As::Cookie(&cx.owner_cookie()), "/api/v2/notes/search?q=lantern")?,
        401,
        "sign_in_required",
    )
}

/// `OR`, `AND` and `NOT` are searched for as words, case aside, as their lower-case spelling is (#272). The archived
/// Kotlin server answers SQLite's FTS5 syntax error with its `SQLException` handler, 503 `storage_unavailable`, so
/// until the comparison is `rust,rust` these go through a client nothing compares, and only Rust is held to finding
/// them.
fn search_operator_words(cx: &Context<'_>) -> anyhow::Result<()> {
    let quiet = cx.client.unrecorded()?;
    for (upper, lower) in [
        ("OR", "or"),
        ("NOT", "not"),
        ("AND+lantern", "and+lantern"),
        ("lantern+OR+lamp", "lantern+or+lamp"),
        ("lantern+NOT+AND", "lantern+not+and"),
    ] {
        let target = format!("/api/v2/notes/search?q={upper}");
        let reply = quiet.get(cx.reader(), &target)?;
        if cx.server.kind == "kotlin" {
            refused(&reply, 503, "storage_unavailable")?;
            continue;
        }
        let found = reply.expect(200)?;
        let words = quiet
            .get(cx.reader(), &format!("/api/v2/notes/search?q={lower}"))?
            .expect(200)?;
        ensure!(
            found.json()? == words.json()?,
            "{target} found {}, {lower} {}",
            found.json()?,
            words.json()?
        );
    }
    Ok(())
}

fn turn(cx: &Context<'_>, body: &Value) -> anyhow::Result<Reply> {
    cx.client.post(cx.reader(), TURNS, body)
}

fn turn_id(reply: &Reply) -> anyhow::Result<String> {
    text(reply.json()?, "turnId")
}

/// Asks to open one of two candidates, and the choice the reply offers.
fn choose(cx: &Context<'_>, screen: i32) -> anyhow::Result<String> {
    let candidates = json!([
        {"optionId": "a", "ordinal": 9, "label": "The Lantern"},
        {"optionId": "b", "ordinal": 9, "label": "The Lantern (large print)", "href": "a.xhtml", "requestedWpm": 180},
    ]);
    let asked = turn(
        cx,
        &json!({"query": "Open chapter 3 at 250 wpm", "screenRevision": screen, "availableCandidates": candidates}),
    )?
    .expect(200)?;
    ensure!(
        asked.json()?["intent"] == "clarify_selection",
        "a choice: {}",
        asked.json()?
    );
    turn_id(&asked)
}

fn turns(cx: &Context<'_>) -> anyhow::Result<()> {
    let (edition, href) = cx.chapter()?;
    for query in ["hello", "set pace to 300", "pace 300?", "Pace 10"] {
        turn(cx, &json!({"query": query}))?.expect(200)?;
    }
    turn(cx, &json!({"query": "hi", "assistantName": "  Ada  "}))?.expect(200)?;
    turn(cx, &json!({"query": "hi", "assistantName": " "}))?.expect(200)?;
    turn(cx, &json!({"query": "hi", "assistantName": "a\u{7}"}))?.expect(200)?;
    // A choice, answered by number; then it is gone.
    let pending = choose(cx, 2)?;
    let second = json!({"query": "the second one", "pendingTurnId": pending, "screenRevision": 2});
    let chosen = turn(cx, &second)?.expect(200)?;
    ensure!(
        chosen.json()?["receipt"]["chosenHref"] == "a.xhtml",
        "the second: {}",
        chosen.json()?
    );
    refused(&turn(cx, &second)?, 409, "clarification_expired")?;
    // By label, once the screen is the one it was asked on.
    let pending = choose(cx, 4)?;
    let label = json!({"query": "the lantern", "pendingTurnId": pending, "screenRevision": 4});
    refused(
        &turn(
            cx,
            &json!({"query": "1", "pendingTurnId": pending, "screenRevision": 5}),
        )?,
        409,
        "screen_revision_changed",
    )?;
    refused(
        &turn(
            cx,
            &json!({"query": "zzz", "pendingTurnId": pending, "screenRevision": 4}),
        )?,
        422,
        "invalid_clarification_choice",
    )?;
    turn(cx, &label)?.expect(200)?;
    // Cancelled, whatever the screen.
    let pending = choose(cx, 1)?;
    turn(
        cx,
        &json!({"query": "Oh, never mind", "pendingTurnId": pending, "screenRevision": 7}),
    )?
    .expect(200)?;
    let pending = choose(cx, 1)?;
    turn(
        cx,
        &json!({"query": "b", "pendingTurnId": pending, "screenRevision": 1}),
    )?
    .expect(200)?;
    lookups(cx, &edition, &href)?;
    replays(cx)
}

/// Lookups in what the reader may read, with and without a chapter opened for this turn only.
fn lookups(cx: &Context<'_>, edition: &str, href: &str) -> anyhow::Result<()> {
    let found = turn(
        cx,
        &json!({"query": "Who promised to keep the lantern?", "editionId": edition}),
    )?
    .expect(200)?;
    ensure!(
        found.json()?["citations"].as_array().is_some_and(|c| !c.is_empty()),
        "a lookup: {}",
        found.json()?
    );
    for body in [
        json!({"query": "What about the river?", "editionId": edition, "temporaryChapterHref": href}),
        json!({"query": "Where is the submarine?", "editionId": edition}),
        json!({"query": "who is it", "editionId": edition}),
        json!({"query": "Mara", "editionId": edition, "href": href, "offset": 12, "screenRevision": 3}),
    ] {
        turn(cx, &body)?.expect(200)?;
    }
    refused(
        &turn(cx, &json!({"query": "Mara", "editionId": MISSING}))?,
        404,
        "book_not_found",
    )
}

/// A turn sent again with its operation answers what was kept, even a reply Kotlin kept.
fn replays(cx: &Context<'_>) -> anyhow::Result<()> {
    let kept = turn(cx, &json!({"query": "anything", "operationId": "seeded-operation"}))?.expect(200)?;
    ensure!(
        kept.json()?["turnId"] == seeded(22).as_str(),
        "the kept reply: {}",
        kept.json()?
    );
    let once = json!({"query": "set pace to 320", "operationId": "assistant-pace"});
    let first = turn(cx, &once)?.expect(200)?;
    let again = turn(cx, &json!({"query": "something else", "operationId": "assistant-pace"}))?.expect(200)?;
    ensure!(first.json()? == again.json()?, "a replay: {}", again.json()?);
    let pending = choose(cx, 1)?;
    let chosen =
        json!({"query": "1", "pendingTurnId": pending, "screenRevision": 1, "operationId": "assistant-choice"});
    turn(cx, &chosen)?.expect(200)?;
    turn(cx, &chosen)?.expect(200)?;
    Ok(())
}

fn turn_refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    for pending in [seeded(20), seeded(21)] {
        refused(
            &turn(
                cx,
                &json!({"query": "1", "pendingTurnId": pending, "screenRevision": 3}),
            )?,
            409,
            "clarification_expired",
        )?;
    }
    refused(
        &turn(cx, &json!({"query": "1", "pendingTurnId": MISSING}))?,
        404,
        "assistant_turn_not_found",
    )?;
    refused(
        &turn(cx, &json!({"query": "hello", "targetDisplayId": MISSING}))?,
        404,
        "display_not_found",
    )?;
    for query in [json!(""), json!("  \n "), json!("a".repeat(1001)), json!("ring\u{7}")] {
        refused(&turn(cx, &json!({"query": query}))?, 422, "invalid_assistant_turn")?;
    }
    turn(cx, &json!({"query": format!(" {} ", "a".repeat(1000))}))?.expect(200)?;
    coded(&cx.client.post_raw(cx.reader(), TURNS, "text/plain", b"{}")?, 415)?;
    let large = format!("{{\"query\": \"{}\"}}", "a".repeat(16_400));
    coded(
        &cx.client
            .post_raw(cx.reader(), TURNS, "application/json", large.as_bytes())?,
        413,
    )?;
    // A body Kotlin's reader refuses is its own.
    coded(&turn(cx, &json!({"query": "hello", "more": 1}))?, 400)?;
    coded(&turn(cx, &json!({"text": "hello"}))?, 400)?;
    refused(
        &cx.client.send(
            Method::POST,
            cx.reader(),
            TURNS,
            Some(&json!({"query": "hello"})),
            &[NO_ORIGIN],
        )?,
        403,
        "untrusted_origin",
    )?;
    signed_out(cx, &Method::POST, TURNS, Some(&json!({"query": "hello"})))?;
    refused(
        &cx.client
            .post(As::Cookie(&cx.owner_cookie()), TURNS, &json!({"query": "hello"}))?,
        401,
        "sign_in_required",
    )
}

fn turn_permission(cx: &Context<'_>) -> anyhow::Result<()> {
    let me = cx.client.get(cx.reader(), "/api/v2/me")?.expect(200)?;
    let page = format!("/api/v2/admin/readers/{}/permissions", text(me.json()?, "id")?);
    let owner = cx.owner_cookie();
    let denied = json!({"libraries": null, "download": true, "upload": true, "metadata": true, "intelligence": false,
        "dailyRequests": null, "monthlyRequests": null});
    cx.client.put(As::Cookie(&owner), &page, &denied)?.expect(200)?;
    let refusals = (|| {
        let hello = json!({"query": "hello"});
        refused(&turn(cx, &hello)?, 403, "permission_denied")?;
        // The permission is checked first, before the Origin.
        let cross = cx
            .client
            .send(Method::POST, cx.reader(), TURNS, Some(&hello), &[NO_ORIGIN])?;
        refused(&cross, 403, "permission_denied")?;
        refused(&cx.client.post(As::Nobody, TURNS, &hello)?, 401, "sign_in_required")?;
        // The reading aids and the search need no Intelligence.
        for path in aids("/api/v2", cx.book) {
            cx.client.get(cx.reader(), &path)?.expect(200)?;
        }
        search(cx, "lantern")?.expect(200)?;
        Ok::<_, anyhow::Error>(())
    })();
    cx.client.delete(As::Cookie(&owner), &page)?.expect(200)?;
    refusals?;
    turn(cx, &json!({"query": "hello"}))?.expect(200)?;
    Ok(())
}

fn clear_history(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = "/api/v2/me/ask-history";
    refused(
        &cx.client.send(Method::DELETE, cx.reader(), path, None, &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    signed_out(cx, &Method::DELETE, path, None)?;
    refused(
        &cx.client.delete(As::Cookie(&cx.owner_cookie()), path)?,
        401,
        "sign_in_required",
    )?;
    cx.client.delete(cx.reader(), path)?.expect(204)?;
    cx.client.delete(cx.reader(), path)?.expect(204)?;
    Ok(())
}
