use anyhow::ensure;
use reqwest::Method;
use serde_json::json;

use super::{MISSING, NOTES, delete_note, note, revision, signed_out, tv, untrusted};
use crate::client::As;
use crate::json::Lookup as _;
use crate::suite::settings::{body_refusals, send};
use crate::suite::{Context, refused, text};

pub(super) fn revisions(cx: &Context<'_>) -> anyhow::Result<()> {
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
        listed.json()?.at("revisions").as_array().is_some_and(|r| r.len() >= 2),
        "{}",
        listed.json()?
    );
    restores(cx, &path)?;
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
        back.json()?.at("body") == "First thought" && revision(back.json()?) == 4,
        "{}",
        back.json()?
    );
    Ok(())
}

pub(super) fn places(cx: &Context<'_>) -> anyhow::Result<()> {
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
        placed.json()?.at("placement").is_null() && placed.json()?.at("start") == 27,
        "{}",
        placed.json()?
    );
    delete_note(cx, &id)
}

pub(super) fn deleted_on_a_tv(cx: &Context<'_>) -> anyhow::Result<()> {
    let tv = tv(cx)?;
    let made = note(cx, 0, 11, "The lantern", "Said on the sofa")?;
    let id = text(&made, "id")?;
    let base = "/api/v2/display/notes";
    let path = format!("{base}/{id}");
    untrusted(cx, Method::DELETE, &path, None)?;
    signed_out(cx, &Method::DELETE, &path, None)?;
    refused(&cx.client.delete(cx.reader(), &path)?, 401, "sign_in_required")?;
    for missing in ["short", MISSING] {
        refused(
            &cx.client.delete(As::Cookie(&tv), &format!("{base}/{missing}"))?,
            404,
            "note_not_found",
        )?;
    }
    cx.client.delete(As::Cookie(&tv), &path)?.expect(204)?;
    refused(&cx.client.delete(As::Cookie(&tv), &path)?, 404, "note_not_found")
}
