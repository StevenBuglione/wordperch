//! A reader's place, chapters and confirmed reading in the prepared book, and the per-book access check before each
//! (Kotlin `ReadingRoutes.kt` and its paired-TV twins): saves with their preconditions, receipts and replays, a TV's
//! saves, recovery codes, completed chapters, the reading reach and ranges, and reading on while the library is down.
//! Each refusal is asked in the order the server checks.
//!
//! A TV is paired for these scenarios and removed by the last that uses it.

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::annotations::pair_tv;
use super::settings::{body_refusals, next_second};
use super::{Context, Scenario, refused, text};
use crate::client::{As, NO_ORIGIN, Payload, Reply};

const MISSING: &str = "00000000-0000-4000-8000-000000000000";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a place saves once per operation",
            run: places,
        },
        Scenario {
            name: "a TV opens at the reader's place and saves its own",
            run: tv_places,
        },
        Scenario {
            name: "chapters, the reach and confirmed ranges",
            run: chapters,
        },
        Scenario {
            name: "a recovery code carries the place",
            run: recovery,
        },
        Scenario {
            name: "a book reads on while its library is down",
            run: library_down,
        },
    ]
}

fn tv(cx: &Context<'_>) -> anyhow::Result<String> {
    cx.state
        .get("reading-tv")
        .context("no TV paired for the reading scenarios")
}

/// The reader's place now: its revision, or 0 when they have none.
fn revision(cx: &Context<'_>, path: &str) -> anyhow::Result<i64> {
    let reply = cx.client.get(cx.reader(), path)?;
    Ok(match reply.status {
        204 => 0,
        200 => reply.json()?["revision"]
            .as_i64()
            .context("a place without a revision")?,
        other => anyhow::bail!("progress: {other}"),
    })
}

/// A save's preconditions for a place now at `revision`.
fn expect_revision(revision: i64) -> (&'static str, String) {
    if revision == 0 {
        ("If-None-Match", "*".to_owned())
    } else {
        ("If-Match", format!("\"{revision}\""))
    }
}

fn put(cx: &Context<'_>, who: As<'_>, path: &str, body: &Value, headers: &[(&str, &str)]) -> anyhow::Result<Reply> {
    cx.client.send(Method::PUT, who, path, Some(body), headers)
}

fn places(cx: &Context<'_>) -> anyhow::Result<()> {
    let (edition, href) = cx.chapter()?;
    let path = format!("/api/v2/editions/{edition}/progress");
    let me = cx.client.get(cx.reader(), "/api/v2/me")?.expect(200)?;
    let principal = text(me.json()?, "id")?;
    let current = revision(cx, &path)?;
    let (name, value) = expect_revision(current);
    let key = "conformance-place-0001";
    let ok = [
        (name, value.as_str()),
        ("Idempotency-Key", key),
        ("WordPerch-Reader", principal.as_str()),
    ];
    let body = json!({"href": href, "offset": 3, "device": " Conformance phone "});
    precondition_refusals(cx, &path, &body, &ok)?;
    refused(&put(cx, As::Nobody, &path, &body, &ok)?, 401, "sign_in_required")?;
    let stranger = [ok[0], ok[1], ("WordPerch-Reader", MISSING)];
    refused(
        &put(cx, cx.reader(), &path, &body, &stranger)?,
        403,
        "checkpoint_reader_changed",
    )?;
    let elsewhere = format!("/api/v2/editions/{MISSING}/progress");
    refused(&put(cx, cx.reader(), &elsewhere, &body, &ok)?, 404, "book_not_found")?;
    let far = json!({"href": href, "offset": 10_000_000});
    refused(&put(cx, cx.reader(), &path, &far, &ok)?, 422, "invalid_anchor")?;
    let lost = json!({"href": "nowhere.xhtml", "offset": 0});
    refused(&put(cx, cx.reader(), &path, &lost, &ok)?, 422, "invalid_anchor")?;
    let saved = put(cx, cx.reader(), &path, &body, &ok)?.expect(200)?;
    let next = current + 1;
    ensure!(
        saved.header_values("etag") == [format!("\"{next}\"")],
        "the save's ETag"
    );
    ensure!(
        saved.json()?["savedBy"] == "Conformance phone",
        "the device's name: {}",
        saved.json()?
    );
    // The same operation again is answered as it was; with another place it is refused.
    let again = put(cx, cx.reader(), &path, &body, &ok)?.expect(200)?;
    ensure!(again.json()?["revision"] == next, "a replay saved again");
    let moved = json!({"href": href, "offset": 4});
    refused(&put(cx, cx.reader(), &path, &moved, &ok)?, 409, "operation_reused")?;
    // Another device's save, made from the revision this one saw before.
    let stale = [ok[0], ("Idempotency-Key", "conformance-place-0002"), ok[2]];
    let behind = put(cx, cx.reader(), &path, &moved, &stale)?;
    refused(&behind, 412, "checkpoint_changed")?;
    ensure!(
        behind.json()?["current"]["revision"] == next,
        "the newer place: {}",
        behind.json()?
    );
    let opened = cx.client.get(cx.reader(), &path)?.expect(200)?;
    ensure!(
        opened.header_values("etag") == [format!("\"{next}\"")],
        "the place's ETag"
    );
    refused(&cx.client.get(cx.reader(), &elsewhere)?, 404, "book_not_found")?;
    refused(&cx.client.get(As::Nobody, &path)?, 401, "sign_in_required")
}

/// A save's refusals before the reader is read: where it comes from, its preconditions, then its body.
fn precondition_refusals(cx: &Context<'_>, path: &str, body: &Value, ok: &[(&str, &str); 3]) -> anyhow::Result<()> {
    let mut away = ok.to_vec();
    away.push(NO_ORIGIN);
    refused(&put(cx, cx.reader(), path, body, &away)?, 403, "untrusted_origin")?;
    let reader = ok[2];
    let missing: [&[(&str, &str)]; 4] = [
        &[],
        &[ok[0], ("Idempotency-Key", "short"), reader],
        &[ok[0], ok[1], ("WordPerch-Reader", "Not-A-Reader")],
        &[("If-Match", "\"1\""), ("If-None-Match", "*"), ok[1], reader],
    ];
    for headers in missing {
        refused(
            &put(cx, cx.reader(), path, body, headers)?,
            428,
            "checkpoint_preconditions",
        )?;
    }
    let plain = Payload::Raw("text/plain", b"{}");
    refused(
        &cx.client.send_payload(Method::PUT, cx.reader(), path, plain, ok)?,
        415,
        "expected_json",
    )?;
    let long = format!("{{\"x\":\"{}\"}}", "a".repeat(2048));
    let large = Payload::Raw("application/json", long.as_bytes());
    refused(
        &cx.client.send_payload(Method::PUT, cx.reader(), path, large, ok)?,
        413,
        "request_too_large",
    )?;
    let broken = Payload::Raw("application/json", b"{");
    refused(
        &cx.client.send_payload(Method::PUT, cx.reader(), path, broken, ok)?,
        400,
        "invalid_checkpoint",
    )
}

fn tv_places(cx: &Context<'_>) -> anyhow::Result<()> {
    pair_tv(cx, cx.reader(), "reading-tv", "reading-tv-id")?;
    let tv = tv(cx)?;
    let (edition, href) = cx.chapter()?;
    let path = format!("/api/v2/display/editions/{edition}/progress");
    let opened = cx.client.get(As::Cookie(&tv), &path)?.expect(200)?;
    let current = opened.json()?["revision"].as_i64().context("no revision")?;
    body_refusals(
        cx,
        As::Cookie(&tv),
        &Method::PUT,
        &path,
        2048,
        "invalid_display_request",
    )?;
    let body = json!({"href": href, "offset": 1_000_000, "expectedRevision": current});
    for who in [
        "wordperch-display=forged",
        "wordperch-display=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
    ] {
        refused(&put(cx, As::Cookie(who), &path, &body, &[])?, 401, "sign_in_required")?;
        refused(&cx.client.get(As::Cookie(who), &path)?, 401, "sign_in_required")?;
    }
    let elsewhere = format!("/api/v2/display/editions/{MISSING}/progress");
    refused(
        &put(cx, As::Cookie(&tv), &elsewhere, &body, &[])?,
        404,
        "book_not_found",
    )?;
    refused(&cx.client.get(As::Cookie(&tv), &elsewhere)?, 404, "book_not_found")?;
    let lost = json!({"href": "nowhere.xhtml", "offset": 0});
    refused(&put(cx, As::Cookie(&tv), &path, &lost, &[])?, 404, "book_not_found")?;
    let behind = json!({"href": href, "offset": 2, "expectedRevision": current + 7});
    let kept = put(cx, As::Cookie(&tv), &path, &behind, &[])?.expect(200)?;
    ensure!(
        kept.json()?["saved"] == false,
        "a newer place was overwritten: {}",
        kept.json()?
    );
    let saved = put(cx, As::Cookie(&tv), &path, &body, &[])?.expect(200)?;
    let place = &saved.json()?["checkpoint"];
    ensure!(
        saved.json()?["saved"] == true && place["revision"] == current + 1,
        "the TV's save: {place}"
    );
    ensure!(place["savedBy"] == "Study TV", "the TV's name: {place}");
    // An older TV sends no revision: its place is saved whatever another device saved.
    let blind = json!({"href": href, "offset": 0});
    put(cx, As::Cookie(&tv), &path, &blind, &[])?.expect(200)?;
    cx.client.get(As::Cookie(&tv), &path)?.expect(200)?;
    Ok(())
}

fn chapters(cx: &Context<'_>) -> anyhow::Result<()> {
    let tv = tv(cx)?;
    let (edition, href) = cx.chapter()?;
    for prefix in ["/api/v2", "/api/v2/display"] {
        let who = if prefix.ends_with("display") {
            As::Cookie(&tv)
        } else {
            cx.reader()
        };
        let chapters = format!("{prefix}/editions/{edition}/chapters");
        cx.client.get(who, &chapters)?.expect(200)?;
        let reach = format!("{prefix}/editions/{edition}/read-ranges/reach");
        cx.client.get(who, &reach)?.expect(200)?;
        refused(
            &cx.client
                .get(who, &format!("{prefix}/editions/{MISSING}/read-ranges/reach"))?,
            404,
            "book_not_found",
        )?;
        let complete = format!("{chapters}/complete");
        body_refusals(cx, who, &Method::POST, &complete, 2048, "invalid_completion")?;
        let done = cx.client.post(who, &complete, &json!({"href": href, "mode": "page"}))?;
        ensure!(matches!(done.status, 200 | 409), "completing: {}", done.status);
        let unknown = cx
            .client
            .post(who, &complete, &json!({"href": "nowhere.xhtml", "mode": "focus"}))?;
        ensure!(unknown.status >= 400, "an unknown chapter completed");
        // A TV always completes as `tv`, whatever mode it sends.
        cx.client
            .post(who, &complete, &json!({"href": href, "mode": "skimmed"}))?;
        refused(
            &cx.client.post(
                who,
                &format!("{prefix}/editions/{MISSING}/chapters/complete"),
                &json!({"href": href, "mode": "page"}),
            )?,
            404,
            "book_not_found",
        )?;
    }
    ranges(cx, &edition, &href)?;
    let id = cx.state.get("reading-tv-id").context("no TV paired")?;
    cx.client
        .delete(cx.reader(), &format!("/api/v2/devices/{id}"))?
        .expect(204)?;
    Ok(())
}

/// The reader's confirmed ranges in a section, and the `href` it names.
fn ranges(cx: &Context<'_>, edition: &str, href: &str) -> anyhow::Result<()> {
    let path = format!("/api/v2/editions/{edition}/read-ranges");
    let found = cx
        .client
        .get(cx.reader(), &format!("{path}?href={href}"))?
        .expect(200)?;
    ensure!(found.json()?["ranges"].is_array(), "no ranges: {}", found.json()?);
    let long = "a".repeat(1025);
    for query in ["", "?href=", "?other=1", &format!("?href={long}")] {
        refused(
            &cx.client.get(cx.reader(), &format!("{path}{query}"))?,
            422,
            "invalid_anchor",
        )?;
    }
    refused(
        &cx.client.get(cx.reader(), &format!("{path}?href=nowhere.xhtml"))?,
        422,
        "invalid_anchor",
    )?;
    refused(
        &cx.client.get(As::Nobody, &format!("{path}?href={href}"))?,
        401,
        "sign_in_required",
    )
}

fn recovery(cx: &Context<'_>) -> anyhow::Result<()> {
    let (edition, _) = cx.chapter()?;
    let base = format!("/api/v2/editions/{edition}/checkpoint-recovery");
    let export = format!("{base}/export");
    refused(
        &cx.client.send(Method::POST, cx.reader(), &export, None, &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    refused(
        &cx.client.send(Method::POST, As::Nobody, &export, None, &[])?,
        401,
        "sign_in_required",
    )?;
    refused(
        &cx.client.send(
            Method::POST,
            cx.reader(),
            &format!("/api/v2/editions/{MISSING}/checkpoint-recovery/export"),
            None,
            &[],
        )?,
        404,
        "book_not_found",
    )?;
    let first = cx
        .client
        .send(Method::POST, cx.reader(), &export, None, &[])?
        .expect(200)?;
    let code = text(first.json()?, "code")?;
    // A second code replaces the first, which no longer names anything.
    next_second();
    cx.client
        .send(Method::POST, cx.reader(), &export, None, &[])?
        .expect(200)?;
    for step in ["preview", "restore"] {
        let path = format!("{base}/{step}");
        body_refusals(
            cx,
            cx.reader(),
            &Method::POST,
            &path,
            2048,
            "invalid_checkpoint_recovery",
        )?;
        refused(
            &cx.client.post(cx.reader(), &path, &json!({"code": "short"}))?,
            422,
            "invalid_checkpoint_recovery",
        )?;
        // The same library: there is nothing to carry the place to.
        refused(
            &cx.client.post(cx.reader(), &path, &json!({"code": code}))?,
            404,
            "checkpoint_recovery_invalid",
        )?;
        refused(
            &cx.client.post(As::Nobody, &path, &json!({"code": code}))?,
            401,
            "sign_in_required",
        )?;
    }
    Ok(())
}

/// The Kavita stand-in answers 503 to every call until this is dropped.
struct Down<'a>(&'a str);

impl<'a> Down<'a> {
    fn start(kavita: &'a str) -> anyhow::Result<Self> {
        switch(kavita, true)?;
        Ok(Self(kavita))
    }
}

impl Drop for Down<'_> {
    fn drop(&mut self) {
        let _ = switch(self.0, false);
    }
}

fn switch(kavita: &str, down: bool) -> anyhow::Result<()> {
    let reply = reqwest::blocking::Client::new()
        .post(format!("{}/stand-in/down", kavita.trim_end_matches('/')))
        .body(if down { "true" } else { "false" })
        .send()?;
    ensure!(
        reply.status().as_u16() == 204,
        "the stand-in didn't switch: {}",
        reply.status()
    );
    Ok(())
}

fn library_down(cx: &Context<'_>) -> anyhow::Result<()> {
    let (edition, href) = cx.chapter()?;
    let down = Down::start(&cx.descriptor.kavita)?;
    // The reader confirmed the book within the last 30 days, so it reads from what the server keeps.
    let place = cx
        .client
        .get(cx.reader(), &format!("/api/v2/editions/{edition}/progress"))?
        .expect(200)?;
    ensure!(place.json()?["href"].is_string(), "no place: {}", place.json()?);
    cx.client
        .get(cx.reader(), &format!("/api/v2/editions/{edition}/chapters"))?
        .expect(200)?;
    cx.client
        .get(
            cx.reader(),
            &format!("/api/v2/editions/{edition}/read-ranges?href={href}"),
        )?
        .expect(200)?;
    drop(down);
    cx.client
        .get(cx.reader(), &format!("/api/v2/editions/{edition}/read-ranges/reach"))?
        .expect(200)?;
    Ok(())
}
