//! A reader's notes once they exist: changing, restoring, placing and deleting them, the notebook's suggestions and
//! flashcards, the highlights view and its export, deleting bookmarks and drafts, and renewing, returning and
//! recalling loans. Each route is asked as the reader and, where it has one, as a paired TV; each refusal is asked in
//! the order the server checks. Notes are made through the book's own routes.
//!
//! A TV is paired once for these scenarios and removed by the last of them. Every note made here is deleted again.

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::settings::{body_refusals, next_second, send};
use super::{Context, Scenario, cookie, refused, text};
use crate::client::{As, NO_ORIGIN, Reply};

const NOTES: &str = "/api/v2/notes";
/// A time after every note's, for a page cursor.
const FAR: i64 = 99_999_999_999;
const MISSING: &str = "00000000-0000-4000-8000-000000000000";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a TV pairs for the notebook",
            run: pair,
        },
        Scenario {
            name: "notes change, keep their revisions and go back",
            run: revisions,
        },
        Scenario {
            name: "notes leave their passage and find another",
            run: places,
        },
        Scenario {
            name: "the notebook suggests merges and tags",
            run: suggestions,
        },
        Scenario {
            name: "the notebook pages and grades flashcards",
            run: notebook,
        },
        Scenario {
            name: "highlights are searched and exported",
            run: highlights,
        },
        Scenario {
            name: "bookmarks and drafts go",
            run: bookmarks,
        },
        Scenario {
            name: "loans are renewed, returned and recalled",
            run: loans,
        },
        Scenario {
            name: "the notebook's TV goes",
            run: unpair,
        },
    ]
}

fn tv(cx: &Context<'_>) -> anyhow::Result<String> {
    cx.state
        .get("notes-tv")
        .context("no TV paired for the notebook scenarios")
}

fn pair(cx: &Context<'_>) -> anyhow::Result<()> {
    pair_tv(cx, cx.reader(), "notes-tv", "notes-tv-id")
}

/// Pairs a TV for `reader`, keeping its cookie and ID in the run's state under these names.
pub(super) fn pair_tv(
    cx: &Context<'_>,
    reader: As<'_>,
    cookie_key: &'static str,
    id_key: &'static str,
) -> anyhow::Result<()> {
    cx.pace("display-pairing", 4)?;
    let pending = cx
        .client
        .post(
            As::Nobody,
            "/api/v2/pairings",
            &json!({"name": "Study TV", "apiMajor": 2}),
        )?
        .expect(201)?;
    let body = pending.json()?;
    let (id, code, proof) = (text(body, "id")?, text(body, "code")?, text(body, "proof")?);
    cx.client
        .post(reader, "/api/v2/pairings/review", &json!({"code": code}))?
        .expect(200)?;
    cx.client
        .post(
            reader,
            &format!("/api/v2/pairings/{id}/approve"),
            &json!({"code": code}),
        )?
        .expect(204)?;
    let exchanged = cx
        .client
        .post(
            As::Nobody,
            &format!("/api/v2/pairings/{id}/exchange"),
            &json!({"proof": proof}),
        )?
        .expect(200)?;
    cx.state.set(cookie_key, cookie(&exchanged, "wordperch-display")?);
    cx.state.set(id_key, id);
    Ok(())
}

fn unpair(cx: &Context<'_>) -> anyhow::Result<()> {
    let id = cx.state.get("notes-tv-id").context("no TV paired")?;
    cx.client
        .delete(cx.reader(), &format!("/api/v2/devices/{id}"))?
        .expect(204)?;
    refused(
        &cx.client.get(As::Cookie(&tv(cx)?), "/api/v2/display/notebook")?,
        401,
        "sign_in_required",
    )
}

/// Refusals for who is asking: nobody signed in, a forged cookie, and a well-formed one nobody issued, of the
/// reader's kind or a TV's.
pub(super) fn signed_out(cx: &Context<'_>, method: &Method, path: &str, body: Option<&Value>) -> anyhow::Result<()> {
    let name = if path.starts_with("/api/v2/display/") {
        "wordperch-display"
    } else {
        "wordperch-reader"
    };
    for who in [
        As::Nobody,
        As::Cookie(&format!("{name}=forged")),
        As::Cookie(&format!("{name}=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA")),
    ] {
        refused(
            &cx.client.send(method.clone(), who, path, body, &[])?,
            401,
            "sign_in_required",
        )?;
    }
    Ok(())
}

/// A request from a page elsewhere.
pub(super) fn untrusted(cx: &Context<'_>, method: Method, path: &str, body: Option<&Value>) -> anyhow::Result<()> {
    refused(
        &cx.client.send(method, cx.reader(), path, body, &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )
}

/// The reader's note on `[start, end)` of the book's first section.
///
/// Notes made in the same second are listed by ID, so the device chooses each one's ID, as an app's offline queue
/// does, each lower than the last: the newest note comes first whether or not a second passed between them, and
/// both servers list them alike.
fn note(cx: &Context<'_>, start: i32, end: i32, quote: &str, body: &str) -> anyhow::Result<Value> {
    let (_, href) = cx.chapter()?;
    let made: u64 = cx.state.get("notes-made").and_then(|n| n.parse().ok()).unwrap_or(0) + 1;
    cx.state.set("notes-made", made.to_string());
    let id = format!("00000000-0000-4000-8000-{:012x}", 0xffff - made);
    let made = cx
        .client
        .post(
            cx.reader(),
            &format!("/api/v2/books/{}/notes", cx.book),
            &json!({"id": id, "href": href, "start": start, "end": end, "quote": quote, "body": body}),
        )?
        .expect(201)?;
    Ok(made.json()?.clone())
}

fn delete_note(cx: &Context<'_>, id: &str) -> anyhow::Result<()> {
    cx.client.delete(cx.reader(), &format!("{NOTES}/{id}"))?.expect(204)?;
    Ok(())
}

fn revision(note: &Value) -> i64 {
    note["revision"].as_i64().unwrap_or_default()
}

fn revisions(cx: &Context<'_>) -> anyhow::Result<()> {
    let made = note(cx, 0, 26, "Mara left the old iron key", "First thought")?;
    let id = text(&made, "id")?;
    let path = format!("{NOTES}/{id}");
    change_refusals(cx, &path)?;
    let changed = send(
        cx,
        Method::PATCH,
        cx.reader(),
        &path,
        &json!({"body": "  Second thought  "}),
    )?
    .expect(200)?;
    ensure!(revision(changed.json()?) == 2, "{}", changed.json()?);
    // The same words again change nothing; an older revision is refused.
    let same = json!({"body": "Second thought", "expectedRevision": 2});
    send(cx, Method::PATCH, cx.reader(), &path, &same)?.expect(200)?;
    refused(
        &send(
            cx,
            Method::PATCH,
            cx.reader(),
            &path,
            &json!({"body": "Third", "expectedRevision": 1}),
        )?,
        409,
        "note_changed",
    )?;
    send(
        cx,
        Method::PATCH,
        cx.reader(),
        &path,
        &json!({"body": "Third thought", "expectedRevision": 2}),
    )?
    .expect(200)?;
    let history = format!("{path}/revisions");
    signed_out(cx, &Method::GET, &history, None)?;
    for missing in ["short", MISSING] {
        refused(
            &cx.client.get(cx.reader(), &format!("{NOTES}/{missing}/revisions"))?,
            404,
            "note_not_found",
        )?;
    }
    let listed = cx.client.get(cx.reader(), &history)?.expect(200)?;
    ensure!(
        listed.json()?["revisions"].as_array().is_some_and(|r| r.len() >= 2),
        "{}",
        listed.json()?
    );
    restores(cx, &path)?;
    // Another reader can't see or change it.
    if let Some(other) = cx.state.get("other") {
        refused(&cx.client.get(As::Cookie(&other), &history)?, 404, "note_not_found")?;
        refused(
            &send(cx, Method::PATCH, As::Cookie(&other), &path, &json!({"body": "Mine"}))?,
            404,
            "note_not_found",
        )?;
        refused(&cx.client.delete(As::Cookie(&other), &path)?, 404, "note_not_found")?;
    }
    untrusted(cx, Method::DELETE, &path, None)?;
    signed_out(cx, &Method::DELETE, &path, None)?;
    refused(
        &cx.client.send(
            Method::DELETE,
            cx.reader(),
            &path,
            None,
            &[("X-WordPerch-Reader", MISSING)],
        )?,
        403,
        "checkpoint_reader_changed",
    )?;
    refused(
        &cx.client.delete(cx.reader(), &format!("{NOTES}/short"))?,
        404,
        "note_not_found",
    )?;
    delete_note(cx, &id)?;
    refused(&cx.client.delete(cx.reader(), &path)?, 404, "note_not_found")?;
    refused(&cx.client.get(cx.reader(), &history)?, 404, "note_not_found")
}

fn change_refusals(cx: &Context<'_>, path: &str) -> anyhow::Result<()> {
    refused(
        &send(
            cx,
            Method::PATCH,
            cx.reader(),
            &format!("{NOTES}/short"),
            &json!({"body": "x"}),
        )?,
        404,
        "note_not_found",
    )?;
    body_refusals(cx, cx.reader(), &Method::PATCH, path, 16_000, "invalid_note")?;
    signed_out(cx, &Method::PATCH, path, Some(&json!({"body": "x"})))?;
    for invalid in [json!({"body": "x\u{0}y"}), json!({"body": "x".repeat(8_001)})] {
        refused(
            &send(cx, Method::PATCH, cx.reader(), path, &invalid)?,
            422,
            "invalid_note",
        )?;
    }
    refused(
        &cx.client.send(
            Method::PATCH,
            cx.reader(),
            path,
            Some(&json!({"body": "x"})),
            &[("X-WordPerch-Reader", MISSING)],
        )?,
        403,
        "checkpoint_reader_changed",
    )?;
    refused(
        &send(
            cx,
            Method::PATCH,
            cx.reader(),
            &format!("{NOTES}/{MISSING}"),
            &json!({"body": "x"}),
        )?,
        404,
        "note_not_found",
    )
}

fn restores(cx: &Context<'_>, path: &str) -> anyhow::Result<()> {
    let restore = format!("{path}/restore");
    body_refusals(cx, cx.reader(), &Method::POST, &restore, 1_000, "invalid_note")?;
    signed_out(
        cx,
        &Method::POST,
        &restore,
        Some(&json!({"revision": 1, "expectedRevision": 3})),
    )?;
    refused(
        &send(
            cx,
            Method::POST,
            cx.reader(),
            &format!("{NOTES}/short/restore"),
            &json!({}),
        )?,
        404,
        "note_not_found",
    )?;
    refused(
        &send(cx, Method::POST, cx.reader(), &restore, &json!({"revision": 1}))?,
        400,
        "invalid_note",
    )?;
    refused(
        &send(
            cx,
            Method::POST,
            cx.reader(),
            &restore,
            &json!({"revision": 1, "expectedRevision": 2}),
        )?,
        409,
        "note_changed",
    )?;
    refused(
        &send(
            cx,
            Method::POST,
            cx.reader(),
            &restore,
            &json!({"revision": 9, "expectedRevision": 3}),
        )?,
        404,
        "note_revision_not_found",
    )?;
    let back = send(
        cx,
        Method::POST,
        cx.reader(),
        &restore,
        &json!({"revision": 1, "expectedRevision": 3}),
    )?
    .expect(200)?;
    ensure!(
        back.json()?["body"] == "First thought" && revision(back.json()?) == 4,
        "{}",
        back.json()?
    );
    Ok(())
}

fn places(cx: &Context<'_>) -> anyhow::Result<()> {
    let made = note(cx, 0, 26, "Mara left the old iron key", "Where it was")?;
    let id = text(&made, "id")?;
    let (_, href) = cx.chapter()?;
    let leave = format!("{NOTES}/{id}/leave");
    untrusted(cx, Method::POST, &leave, None)?;
    signed_out(cx, &Method::POST, &leave, None)?;
    for missing in ["short", MISSING] {
        refused(
            &cx.client.send(
                Method::POST,
                cx.reader(),
                &format!("{NOTES}/{missing}/leave"),
                None,
                &[],
            )?,
            404,
            "note_not_found",
        )?;
    }
    cx.client
        .send(Method::POST, cx.reader(), &leave, None, &[])?
        .expect(204)?;
    let place = format!("{NOTES}/{id}/place");
    let spot = json!({"href": href, "start": 27, "end": 50});
    body_refusals(cx, cx.reader(), &Method::POST, &place, 2_000, "invalid_note")?;
    signed_out(cx, &Method::POST, &place, Some(&spot))?;
    refused(
        &send(cx, Method::POST, cx.reader(), &format!("{NOTES}/short/place"), &spot)?,
        404,
        "note_not_found",
    )?;
    refused(
        &send(
            cx,
            Method::POST,
            cx.reader(),
            &format!("{NOTES}/{MISSING}/place"),
            &spot,
        )?,
        404,
        "note_not_found",
    )?;
    for invalid in [
        json!({"href": "nowhere.xhtml", "start": 0, "end": 4}),
        json!({"href": href, "start": 5, "end": 5}),
        json!({"href": href, "start": -1, "end": 4}),
        json!({"href": href, "start": 0, "end": 100_000}),
    ] {
        refused(
            &send(cx, Method::POST, cx.reader(), &place, &invalid)?,
            422,
            "invalid_note",
        )?;
    }
    let placed = send(cx, Method::POST, cx.reader(), &place, &spot)?.expect(200)?;
    ensure!(
        placed.json()?["placement"].is_null() && placed.json()?["start"] == 27,
        "{}",
        placed.json()?
    );
    delete_note(cx, &id)
}

fn suggestions(cx: &Context<'_>) -> anyhow::Result<()> {
    let notes = [
        note(cx, 0, 26, "Mara left the old iron key", "The key #iron")?,
        note(cx, 0, 26, "Mara left the old iron key", "Same passage #iron")?,
        note(cx, 27, 50, "with Jory by the river.", "The iron key goes on")?,
        note(cx, 51, 64, "Jory promised", "A promise #promise")?,
    ];
    let ids: Vec<String> = notes.iter().map(|n| text(n, "id")).collect::<anyhow::Result<_>>()?;
    let listed = cx
        .client
        .get(cx.reader(), &format!("{NOTES}/suggestions"))?
        .expect(200)?;
    let offered: Vec<String> = listed.json()?["suggestions"]
        .as_array()
        .context("no suggestions")?
        .iter()
        .filter_map(|s| s["id"].as_str().map(str::to_owned))
        .collect();
    ensure!(offered.len() >= 2, "{}", listed.json()?);
    let accept = format!("{NOTES}/suggestions/accept");
    body_refusals(cx, cx.reader(), &Method::POST, &accept, 16_000, "invalid_note")?;
    let operation = "00000000-0000-4000-8000-0000000000a1";
    signed_out(
        cx,
        &Method::POST,
        &accept,
        Some(&json!({"operation": operation, "ids": []})),
    )?;
    for (invalid, status, code) in [
        (json!({"operation": "x", "ids": [offered[0]]}), 422, "invalid_note"),
        (
            json!({"operation": operation, "ids": [MISSING]}),
            404,
            "suggestion_not_found",
        ),
        (json!({"operation": operation}), 400, "invalid_note"),
    ] {
        refused(&send(cx, Method::POST, cx.reader(), &accept, &invalid)?, status, code)?;
    }
    let nothing = json!({"operation": "00000000-0000-4000-8000-0000000000a0", "ids": []});
    send(cx, Method::POST, cx.reader(), &accept, &nothing)?.expect(200)?;
    let batch = json!({"operation": operation, "ids": [offered[0], offered[0]]});
    let first = send(cx, Method::POST, cx.reader(), &accept, &batch)?.expect(200)?;
    // The same operation again returns what it did the first time.
    let again = send(cx, Method::POST, cx.reader(), &accept, &batch)?.expect(200)?;
    ensure!(first.json()? == again.json()?, "{} != {}", first.json()?, again.json()?);
    let rest = json!({"operation": "00000000-0000-4000-8000-0000000000a2", "ids": offered[1..]});
    send(cx, Method::POST, cx.reader(), &accept, &rest)?.expect(200)?;
    skips(cx, &offered[0])?;
    for id in ids {
        let gone = cx.client.delete(cx.reader(), &format!("{NOTES}/{id}"))?;
        ensure!(matches!(gone.status, 204 | 404), "deleting a note: {}", gone.status);
    }
    Ok(())
}

fn skips(cx: &Context<'_>, offered: &str) -> anyhow::Result<()> {
    let skip = format!("{NOTES}/suggestions/{offered}/skip");
    untrusted(cx, Method::POST, &skip, None)?;
    signed_out(cx, &Method::POST, &skip, None)?;
    refused(
        &cx.client.send(
            Method::POST,
            cx.reader(),
            &format!("{NOTES}/suggestions/short/skip"),
            None,
            &[],
        )?,
        404,
        "suggestion_not_found",
    )?;
    refused(
        &cx.client.send(
            Method::POST,
            cx.reader(),
            &format!("{NOTES}/suggestions/{MISSING}/skip"),
            None,
            &[],
        )?,
        404,
        "suggestion_not_found",
    )?;
    // Accepted already: nothing left to skip.
    let skipped = cx.client.send(Method::POST, cx.reader(), &skip, None, &[])?;
    ensure!(matches!(skipped.status, 204 | 404), "skip: {}", skipped.status);
    Ok(())
}

fn notebook(cx: &Context<'_>) -> anyhow::Result<()> {
    let cards = [
        note(
            cx,
            0,
            26,
            "Mara left the old iron key",
            "Who kept the key?\n\nJory\n\n#flashcard",
        )?,
        note(
            cx,
            27,
            50,
            "with Jory by the river.",
            "Where?\n\nThe river\n\n#flashcard",
        )?,
        note(cx, 51, 64, "Jory promised", "")?,
    ];
    let tv = tv(cx)?;
    let mut reviews = vec![Value::Null; 2];
    for (who, path) in [
        (cx.reader(), "/api/v2/notebook"),
        (As::Cookie(&tv), "/api/v2/display/notebook"),
    ] {
        signed_out(cx, &Method::GET, path, None)?;
        let page = cx.client.get(who, path)?.expect(200)?;
        let entries = page.json()?["notes"].as_array().context("no notes")?.clone();
        let last = entries.last().context("an empty notebook")?;
        // The page after an entry, with a fixed time in place of the entry's, so both servers are asked the same.
        let id = text(last, "id")?;
        for at in [0, FAR] {
            cx.client
                .get(who, &format!("{path}?before={at}&afterId={id}"))?
                .expect(200)?;
        }
        for query in [
            "before=5",
            "afterId=x",
            "before=soon&afterId=x",
            &format!("before=1&afterId={}", "x".repeat(257)),
        ] {
            refused(
                &cx.client.get(who, &format!("{path}?{query}"))?,
                422,
                "invalid_catalog_query",
            )?;
        }
        for (card, review) in cards.iter().zip(reviews.iter_mut()) {
            if let Some(found) = entries.iter().find(|e| e["id"] == card["id"]) {
                *review = found["review"].clone();
            }
        }
    }
    let reviews: Vec<String> = reviews.iter().map(|r| text(r, "id")).collect::<anyhow::Result<_>>()?;
    grades(cx, &tv, &reviews)?;
    for card in &cards {
        delete_note(cx, &text(card, "id")?)?;
    }
    Ok(())
}

/// The reader grades the first card and the TV the second.
fn grades(cx: &Context<'_>, tv: &str, reviews: &[String]) -> anyhow::Result<()> {
    let tv_id = cx.state.get("notes-tv-id").context("no TV paired")?;
    for (n, (who, path, header, owner)) in [
        (cx.reader(), "/api/v2/notebook/review", "X-WordPerch-Reader", None),
        (
            As::Cookie(tv),
            "/api/v2/display/notebook/review",
            "X-WordPerch-Display",
            Some(tv_id.as_str()),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let review = &reviews[n];
        let operation = format!("00000000-0000-4000-8000-0000000000b{n}");
        let grade = json!({"reviewId": review, "revision": 0, "recalled": n == 0, "operationId": operation});
        body_refusals(cx, who, &Method::POST, path, 512, "invalid_card_grade")?;
        signed_out(cx, &Method::POST, path, Some(&grade))?;
        refused(
            &cx.client
                .send(Method::POST, who, path, Some(&grade), &[(header, MISSING)])?,
            403,
            "checkpoint_reader_changed",
        )?;
        grade_refusals(cx, who, path, review, &operation)?;
        let headers: Vec<(&str, &str)> = owner.map_or_else(Vec::new, |o| vec![(header, o)]);
        let graded = cx
            .client
            .send(Method::POST, who, path, Some(&grade), &headers)?
            .expect(200)?;
        // The same grade again returns the card as it is; its operation for another grade is refused, and so is a
        // card that isn't due.
        let replay = send(cx, Method::POST, who, path, &grade)?.expect(200)?;
        ensure!(
            graded.json()? == replay.json()?,
            "{} != {}",
            graded.json()?,
            replay.json()?
        );
        let mut reused = grade.clone();
        reused["recalled"] = json!(n != 0);
        refused(&send(cx, Method::POST, who, path, &reused)?, 409, "operation_reused")?;
        let later = json!({"reviewId": review, "revision": 1, "recalled": true,
            "operationId": format!("00000000-0000-4000-8000-0000000000c{n}")});
        refused(&send(cx, Method::POST, who, path, &later)?, 409, "card_review_changed")?;
    }
    Ok(())
}

fn grade_refusals(cx: &Context<'_>, who: As<'_>, path: &str, review: &str, operation: &str) -> anyhow::Result<()> {
    for (invalid, status, code) in [
        (
            json!({"reviewId": "x", "revision": 0, "recalled": true, "operationId": operation}),
            422,
            "invalid_card_grade",
        ),
        (
            json!({"reviewId": review, "revision": -1, "recalled": true, "operationId": operation}),
            422,
            "invalid_card_grade",
        ),
        (
            json!({"reviewId": review, "revision": 0, "recalled": true, "operationId": "x"}),
            422,
            "invalid_card_grade",
        ),
        (
            json!({"reviewId": "0".repeat(32), "revision": 0, "recalled": true, "operationId": operation}),
            404,
            "note_not_found",
        ),
        (
            json!({"reviewId": review, "revision": 3, "recalled": true, "operationId": operation}),
            409,
            "card_review_changed",
        ),
    ] {
        refused(&send(cx, Method::POST, who, path, &invalid)?, status, code)?;
    }
    Ok(())
}

fn highlights(cx: &Context<'_>) -> anyhow::Result<()> {
    // An export lists a chapter's highlights oldest first, to the second: each is made in a second of its own, so
    // both servers write them in the same order.
    let mut made = Vec::new();
    for (start, end, quote, body) in [
        (0, 26, "Mara left the old iron key", "Keys, keys #Iron and #sea"),
        (27, 50, "with Jory by the river.", ""),
        (51, 64, "Jory promised", "=SUM(1) \"quoted\", #promise"),
    ] {
        next_second();
        made.push(note(cx, start, end, quote, body)?);
    }
    let tv = tv(cx)?;
    for (who, path) in [
        (cx.reader(), "/api/v2/highlights"),
        (As::Cookie(&tv), "/api/v2/display/highlights"),
    ] {
        signed_out(cx, &Method::GET, path, None)?;
        for query in [
            "",
            "q=iron",
            "q=%23iron+key",
            "q=lantern",
            "tag=%23IRON",
            "tag=sea&q=keys",
            &format!("book={}", cx.book),
            "from=0&to=99999999999",
            "q=+++",
            "q=chapter+1",
        ] {
            cx.client.get(who, &format!("{path}?{query}"))?.expect(200)?;
        }
        for query in [
            "from=soon",
            "to=1.5",
            "from=5&to=5",
            "from=-1",
            &format!("q={}", "q".repeat(201)),
            &format!("tag={}", "t".repeat(41)),
            &format!("book={}", "b".repeat(65)),
            "cursor=nothing",
            "cursor=12.",
            &format!("cursor=1.{}", "x".repeat(96)),
        ] {
            refused(
                &cx.client.get(who, &format!("{path}?{query}"))?,
                422,
                "invalid_highlight_query",
            )?;
        }
        let first = cx.client.get(who, &format!("{path}?q=jory"))?.expect(200)?;
        let shown = first.json()?["highlights"].as_array().context("no highlights")?;
        // A cursor holds a time; fixed ones, so both servers are asked the same.
        if let Some(last) = shown.first() {
            let id = text(last, "id")?;
            for at in [0, FAR] {
                cx.client
                    .get(who, &format!("{path}?q=jory&cursor={at}.{id}"))?
                    .expect(200)?;
            }
        }
    }
    exports(cx)?;
    for n in &made {
        delete_note(cx, &text(n, "id")?)?;
    }
    Ok(())
}

fn exports(cx: &Context<'_>) -> anyhow::Result<()> {
    let link = "/api/v2/highlights/export-link";
    body_refusals(cx, cx.reader(), &Method::POST, link, 2_000, "invalid_export")?;
    signed_out(cx, &Method::POST, link, Some(&json!({"format": "csv"})))?;
    for (invalid, status, code) in [
        (json!({"format": "pdf"}), 422, "invalid_export"),
        (
            json!({"format": "csv", "filter": {"from": 9, "to": 3}}),
            422,
            "invalid_highlight_query",
        ),
        (json!({"filter": {}}), 400, "invalid_export"),
    ] {
        refused(&send(cx, Method::POST, cx.reader(), link, &invalid)?, status, code)?;
    }
    for request in [
        json!({"format": "markdown"}),
        json!({"format": "markdown", "filter": {"q": "jory", "tag": "promise", "from": 0, "to": 99_999_999_999_i64}}),
        json!({"format": "csv", "filter": {"q": "nothing like this"}}),
    ] {
        let issued = send(cx, Method::POST, cx.reader(), link, &request)?.expect(200)?;
        let path = format!("/{}", text(issued.json()?, "path")?);
        cx.client.get(As::Nobody, &path)?.expect(200)?;
        // A link works once.
        refused(&cx.client.get(As::Nobody, &path)?, 401, "sign_in_required")?;
    }
    let export = "/api/v2/highlights/export";
    signed_out(cx, &Method::GET, export, None)?;
    refused(
        &cx.client
            .get(As::Nobody, &format!("{export}?ticket={}", "A".repeat(43)))?,
        401,
        "sign_in_required",
    )?;
    for query in [
        "",
        "format=markdown&tag=iron",
        "format=csv&q=nothing+like+this",
        "ticket=short",
    ] {
        let file = cx.client.get(cx.reader(), &format!("{export}?{query}"))?.expect(200)?;
        ensure!(
            file.headers.get("content-disposition").is_some(),
            "the export has no file name"
        );
    }
    for (query, code) in [
        ("format=pdf", "invalid_export"),
        ("from=soon", "invalid_highlight_query"),
        ("from=9&to=3", "invalid_highlight_query"),
    ] {
        refused(&cx.client.get(cx.reader(), &format!("{export}?{query}"))?, 422, code)?;
    }
    Ok(())
}

fn bookmarks(cx: &Context<'_>) -> anyhow::Result<()> {
    let (_, href) = cx.chapter()?;
    let tv = tv(cx)?;
    let made = format!("/api/v2/books/{}/bookmarks", cx.book);
    for (n, (who, base)) in [
        (cx.reader(), "/api/v2/bookmarks"),
        (As::Cookie(&tv), "/api/v2/display/bookmarks"),
    ]
    .into_iter()
    .enumerate()
    {
        let mark = json!({"href": href, "offset": 3 + n, "excerpt": "The lantern"});
        let id = text(cx.client.post(cx.reader(), &made, &mark)?.expect(201)?.json()?, "id")?;
        let path = format!("{base}/{id}");
        untrusted(cx, Method::DELETE, &path, None)?;
        signed_out(cx, &Method::DELETE, &path, None)?;
        if n == 1 {
            // A TV's cookie must be well formed before the bookmark's ID is read; a reader's is read after.
            for who in [As::Nobody, As::Cookie("wordperch-display=forged")] {
                refused(
                    &cx.client.delete(who, &format!("{base}/short"))?,
                    401,
                    "sign_in_required",
                )?;
            }
        }
        refused(
            &cx.client.delete(who, &format!("{base}/short"))?,
            404,
            "bookmark_not_found",
        )?;
        refused(
            &cx.client.delete(who, &format!("{base}/{MISSING}"))?,
            404,
            "bookmark_not_found",
        )?;
        if let Some(other) = cx.state.get("other") {
            refused(
                &cx.client
                    .delete(As::Cookie(&other), &format!("/api/v2/bookmarks/{id}"))?,
                404,
                "bookmark_not_found",
            )?;
        }
        cx.client.delete(who, &path)?.expect(204)?;
        refused(&cx.client.delete(who, &path)?, 404, "bookmark_not_found")?;
    }
    drafts(cx, &tv, &href)
}

fn drafts(cx: &Context<'_>, tv: &str, href: &str) -> anyhow::Result<()> {
    let id = "00000000-0000-4000-8000-0000000000d1";
    cx.client
        .post(
            As::Cookie(tv),
            &format!("/api/v2/display/books/{}/note-drafts", cx.book),
            &json!({"id": id, "href": href, "start": 0, "end": 26, "quote": "Mara left the old iron key", "body": "Later"}),
        )?
        .expect(201)?;
    let path = format!("/api/v2/note-drafts/{id}");
    untrusted(cx, Method::DELETE, &path, None)?;
    signed_out(cx, &Method::DELETE, &path, None)?;
    refused(
        &cx.client.delete(cx.reader(), "/api/v2/note-drafts/short")?,
        404,
        "note_not_found",
    )?;
    if let Some(other) = cx.state.get("other") {
        cx.client.delete(As::Cookie(&other), &path)?.expect(204)?;
    }
    cx.client.delete(cx.reader(), &path)?.expect(204)?;
    // Gone already, or never there: nothing to say.
    cx.client.delete(cx.reader(), &path)?.expect(204)?;
    cx.client
        .delete(cx.reader(), &format!("/api/v2/note-drafts/{MISSING}"))?
        .expect(204)?;
    let left = cx.client.get(cx.reader(), "/api/v2/note-drafts")?.expect(200)?;
    ensure!(
        left.json()?["drafts"].as_array().is_some_and(Vec::is_empty),
        "{}",
        left.json()?
    );
    Ok(())
}

/// The reader lends the book to the household's other reader, who renews and returns it; lent again, the reader
/// recalls it.
fn loans(cx: &Context<'_>) -> anyhow::Result<()> {
    for missing in ["short", MISSING] {
        let renew = format!("/api/v2/loans/{missing}/renew");
        refused(
            &cx.client.send(Method::POST, cx.reader(), &renew, None, &[])?,
            404,
            "loan_not_found",
        )?;
        refused(
            &cx.client.delete(cx.reader(), &format!("/api/v2/loans/{missing}"))?,
            404,
            "loan_not_found",
        )?;
    }
    let Some(other) = cx.state.get("other") else {
        return Ok(());
    };
    let borrower = text(
        cx.client.get(As::Cookie(&other), "/api/v2/me")?.expect(200)?.json()?,
        "id",
    )?;
    let path = format!("/api/v2/books/{}/loans", cx.book);
    let lent = cx.client.post(cx.reader(), &path, &json!({"borrower": borrower}))?;
    if lent.status != 201 {
        // The other reader's libraries hold the book already: nothing to lend.
        refused(&lent, 409, "borrower_has_book")?;
        return Ok(());
    }
    let loan = loan_id(&lent)?;
    let renew = format!("/api/v2/loans/{loan}/renew");
    let end = format!("/api/v2/loans/{loan}");
    untrusted(cx, Method::POST, &renew, None)?;
    signed_out(cx, &Method::POST, &renew, None)?;
    untrusted(cx, Method::DELETE, &end, None)?;
    signed_out(cx, &Method::DELETE, &end, None)?;
    // Only the borrower renews, once.
    refused(
        &cx.client.send(Method::POST, cx.reader(), &renew, None, &[])?,
        404,
        "loan_not_found",
    )?;
    cx.client
        .send(Method::POST, As::Cookie(&other), &renew, None, &[])?
        .expect(200)?;
    refused(
        &cx.client.send(Method::POST, As::Cookie(&other), &renew, None, &[])?,
        409,
        "loan_renewed",
    )?;
    cx.client.delete(As::Cookie(&other), &end)?.expect(204)?;
    refused(&cx.client.delete(As::Cookie(&other), &end)?, 404, "loan_not_found")?;
    let again = cx
        .client
        .post(cx.reader(), &path, &json!({"borrower": borrower}))?
        .expect(201)?;
    let recalled = format!("/api/v2/loans/{}", loan_id(&again)?);
    cx.client.delete(cx.reader(), &recalled)?.expect(204)?;
    refused(&cx.client.delete(cx.reader(), &recalled)?, 404, "loan_not_found")
}

/// The open loan in a book's loans.
fn loan_id(reply: &Reply) -> anyhow::Result<String> {
    let body = reply.json()?;
    body["lent"]
        .as_array()
        .and_then(|l| l.first())
        .and_then(|l| l["id"].as_str())
        .map(str::to_owned)
        .with_context(|| format!("no open loan in {body}"))
}
