use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::{FAR, MISSING, NOTES, delete_note, note, signed_out, tv, untrusted};
use crate::client::As;
use crate::json::Lookup as _;
use crate::suite::settings::{body_refusals, send};
use crate::suite::{Context, nth, refused, text};

pub(super) fn suggestions(cx: &Context<'_>) -> anyhow::Result<()> {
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
    let offered: Vec<String> = listed
        .json()?
        .at("suggestions")
        .as_array()
        .context("no suggestions")?
        .iter()
        .filter_map(|s| s.at("id").as_str().map(str::to_owned))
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
        (
            json!({"operation": "x", "ids": [nth(&offered, 0)?]}),
            422,
            "invalid_note",
        ),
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
    let batch = json!({"operation": operation, "ids": [nth(&offered, 0)?, nth(&offered, 0)?]});
    let first = send(cx, Method::POST, cx.reader(), &accept, &batch)?.expect(200)?;
    let again = send(cx, Method::POST, cx.reader(), &accept, &batch)?.expect(200)?;
    ensure!(first.json()? == again.json()?, "{} != {}", first.json()?, again.json()?);
    let rest = json!({"operation": "00000000-0000-4000-8000-0000000000a2", "ids": offered.get(1..).context("one note offered")?});
    send(cx, Method::POST, cx.reader(), &accept, &rest)?.expect(200)?;
    skips(cx, nth(&offered, 0)?)?;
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
    let skipped = cx.client.send(Method::POST, cx.reader(), &skip, None, &[])?;
    ensure!(matches!(skipped.status, 204 | 404), "skip: {}", skipped.status);
    Ok(())
}

pub(super) fn notebook(cx: &Context<'_>) -> anyhow::Result<()> {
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
        let entries = page.json()?.at("notes").as_array().context("no notes")?.clone();
        let last = entries.last().context("an empty notebook")?;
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
            if let Some(found) = entries.iter().find(|e| e.at("id") == card.at("id")) {
                *review = found.at("review").clone();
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
        let review = nth(reviews, n)?;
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
        let replay = send(cx, Method::POST, who, path, &grade)?.expect(200)?;
        ensure!(
            graded.json()? == replay.json()?,
            "{} != {}",
            graded.json()?,
            replay.json()?
        );
        let mut reused = grade.clone();
        reused.put("recalled", json!(n != 0))?;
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
