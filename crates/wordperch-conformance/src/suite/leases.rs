//! Reporting reading and shared reading (Kotlin `EvidenceWriter` and `reading/SharedReading.kt`, behind
//! `ReadingRoutes.kt` and `DisplayRoutes.kt`): a device's writer lease on the reader's reading, its numbered batches
//! with their dwell, replays and conflicts, and its release; a shared reading the browser starts on its TV, read and
//! commanded from both sides, handed over and back, and stopped. Each refusal is asked in the order the server checks.
//!
//! The waits are fixed and far from the dwell a batch needs either way: a batch sent at once over many words is
//! always too early, and one over a few words sent after a pause always counts. The TV is paired here and removed at
//! the end, and every lease and session ends, so the install is left as it was apart from the reading recorded.

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::annotations::pair_tv;
use super::settings::body_refusals;
use super::{Context, Scenario, refused, text};
use crate::client::{As, NO_ORIGIN, Reply};

const MISSING: &str = "00000000-0000-4000-8000-000000000000";
const FIRST: &str = "31111111-1111-4111-8111-111111111111";
const SECOND: &str = "32222222-2222-4222-8222-222222222222";
const THIRD: &str = "33333333-3333-4333-8333-333333333333";
const UNKNOWN_TV: &str = "wordperch-display=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

/// Long enough for a batch over a few words to count, whatever the server's own timing.
const PAUSE: std::time::Duration = std::time::Duration::from_millis(700);

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a device takes the reader's writer lease and reports its reading",
            run: writer,
        },
        Scenario {
            name: "a shared reading runs between the browser and its TV",
            run: shared,
        },
    ]
}

/// The edition, its first section, the section's text and the TV paired for these scenarios (paired on first use).
fn setting(cx: &Context<'_>) -> anyhow::Result<(String, String, String, String)> {
    if cx.state.get("lease-tv").is_none() {
        pair_tv(cx, cx.reader(), "lease-tv", "lease-tv-id")?;
    }
    let tv = cx.state.get("lease-tv").context("no TV paired")?;
    let (edition, href) = cx.chapter()?;
    let section = cx
        .client
        .get(
            As::Cookie(&tv),
            &format!("/api/v2/display/editions/{edition}/section?href={href}"),
        )?
        .expect(200)?;
    Ok((edition, href, text(section.json()?, "text")?, tv))
}

/// The UTF-16 offset just after the `words`-th word that starts at or after `from`, or the text's end.
fn after_words(text: &str, from: i64, words: usize) -> i64 {
    let (mut at, mut seen, mut inside) = (0_i64, 0, false);
    for c in text.chars() {
        let blank = c.is_whitespace();
        if at >= from {
            if inside && blank {
                seen += 1;
                if seen == words {
                    return at;
                }
            }
            inside = !blank;
        }
        at += i64::try_from(c.len_utf16()).unwrap_or(2);
    }
    at
}

fn post(cx: &Context<'_>, who: As<'_>, path: &str, body: &Value) -> anyhow::Result<Reply> {
    cx.client.post(who, path, body)
}

/// `body` with `key` set to `value`.
fn with(body: &Value, key: &str, value: Value) -> Value {
    let mut out = body.clone();
    out[key] = value;
    out
}

fn writer(cx: &Context<'_>) -> anyhow::Result<()> {
    let (edition, href, words, tv) = setting(cx)?;
    let web = format!("/api/v2/editions/{edition}/read-ranges");
    let display = format!("/api/v2/display/editions/{edition}/read-ranges");
    let start = json!({"href": href, "offset": 0, "baseRevision": place_revision(cx, &edition)?});
    start_refusals(cx, &format!("{web}/writer"), cx.reader(), &start, &edition)?;
    let lease = post(cx, cx.reader(), &format!("{web}/writer"), &start)?.expect(200)?;
    let epoch = text_of(&lease, "epoch")?;
    let offset = lease.json()?["offset"].as_i64().context("no offset")?;
    // Sent at once over every word of the section, a batch is far too early to count.
    let far = after_words(&words, offset, 60).min(offset + 2048);
    let early = json!({"epoch": epoch, "sequence": 1, "end": far, "operationId": FIRST});
    refused(&post(cx, cx.reader(), &web, &early)?, 409, "reading_batch_too_early")?;
    // One lease for the reader: no other device's, and not a second of this one's.
    for (who, path) in [(cx.reader(), &web), (As::Cookie(&tv), &display)] {
        refused(
            &post(cx, who, &format!("{path}/writer"), &start)?,
            409,
            "reading_writer_busy",
        )?;
    }
    batches(cx, &edition, &epoch, &words, offset, &tv)?;
    let found = cx.client.get(cx.reader(), &format!("{web}?href={href}"))?.expect(200)?;
    ensure!(
        found.json()?["ranges"].as_array().is_some_and(|r| !r.is_empty()),
        "nothing confirmed: {}",
        found.json()?
    );
    release(cx, &format!("{web}/writer"), cx.reader(), &epoch)?;
    // Released, the batch's lease is gone; the TV may take the reader's lease now, from the place as it is.
    let batch = json!({"epoch": epoch, "sequence": 2, "end": offset + 1, "operationId": SECOND});
    refused(&post(cx, cx.reader(), &web, &batch)?, 409, "reading_writer_expired")?;
    tv_writer(cx, &display, &tv, &href, &words)
}

/// The revision of the reader's place in `edition`, 0 when they have none.
fn place_revision(cx: &Context<'_>, edition: &str) -> anyhow::Result<i64> {
    let place = cx
        .client
        .get(cx.reader(), &format!("/api/v2/editions/{edition}/progress"))?;
    Ok(if place.status == 200 {
        place.json()?["revision"].as_i64().context("no revision")?
    } else {
        0
    })
}

fn text_of(reply: &Reply, key: &str) -> anyhow::Result<String> {
    text(reply.json()?, key)
}

/// A lease's start refused in the server's order: the body, its fields, the reader, the book and the place.
fn start_refusals(cx: &Context<'_>, path: &str, who: As<'_>, start: &Value, edition: &str) -> anyhow::Result<()> {
    body_refusals(cx, who, &Method::POST, path, 2048, "invalid_reading_batch")?;
    for bad in [
        with(start, "href", json!("")),
        with(start, "href", json!("h".repeat(1025))),
        with(start, "baseRevision", json!(-1)),
    ] {
        refused(&post(cx, who, path, &bad)?, 422, "invalid_reading_batch")?;
    }
    refused(&post(cx, As::Nobody, path, start)?, 401, "sign_in_required")?;
    let elsewhere = path.replace(edition, MISSING);
    refused(&post(cx, who, &elsewhere, start)?, 404, "book_not_found")?;
    for bad in [
        with(start, "offset", json!(10_000_000)),
        with(start, "offset", json!(-1)),
        with(start, "href", json!("nowhere.xhtml")),
    ] {
        refused(&post(cx, who, path, &bad)?, 422, "invalid_anchor")?;
    }
    let ahead = with(
        start,
        "baseRevision",
        json!(start["baseRevision"].as_i64().unwrap_or(0) + 1),
    );
    refused(&post(cx, who, path, &ahead)?, 409, "reading_revision_changed")
}

/// The lease's batches: refused, too early, counted, replayed and conflicting, and another device's.
fn batches(cx: &Context<'_>, edition: &str, epoch: &str, text: &str, offset: i64, tv: &str) -> anyhow::Result<()> {
    let web = &format!("/api/v2/editions/{edition}/read-ranges");
    let display = &format!("/api/v2/display/editions/{edition}/read-ranges");
    body_refusals(cx, cx.reader(), &Method::POST, web, 2048, "invalid_reading_batch")?;
    let near = after_words(text, offset, 3);
    let batch = json!({"epoch": epoch, "sequence": 1, "end": near, "operationId": FIRST});
    for bad in [
        with(&batch, "epoch", json!("NOT-AN-EPOCH")),
        with(&batch, "operationId", json!("not-an-operation")),
        with(&batch, "sequence", json!(0)),
    ] {
        refused(&post(cx, cx.reader(), web, &bad)?, 422, "invalid_reading_batch")?;
    }
    refused(&post(cx, As::Nobody, web, &batch)?, 401, "sign_in_required")?;
    let elsewhere = web.replace(edition, MISSING);
    refused(&post(cx, cx.reader(), &elsewhere, &batch)?, 404, "book_not_found")?;
    // Another epoch, and the right one from another device, aren't this lease's.
    let other = with(&batch, "epoch", json!(MISSING));
    refused(&post(cx, cx.reader(), web, &other)?, 409, "reading_writer_expired")?;
    refused(
        &post(cx, As::Cookie(tv), display, &batch)?,
        409,
        "reading_writer_expired",
    )?;
    std::thread::sleep(PAUSE);
    let counted = batch;
    let ack = post(cx, cx.reader(), web, &counted)?.expect(200)?;
    ensure!(
        ack.json()?["sequence"] == 1 && ack.json()?["end"] == near,
        "the batch: {}",
        ack.json()?
    );
    // The same batch again is answered as before; another with its number or its operation is refused.
    let again = post(cx, cx.reader(), web, &counted)?.expect(200)?;
    ensure!(again.json()?["end"] == near, "the replay: {}", again.json()?);
    refused(
        &post(cx, cx.reader(), web, &with(&counted, "operationId", json!(SECOND)))?,
        409,
        "reading_batch_conflict",
    )?;
    let reused = with(&with(&counted, "sequence", json!(2)), "end", json!(near + 1));
    refused(&post(cx, cx.reader(), web, &reused)?, 409, "reading_batch_conflict")?;
    let skipped = with(&with(&reused, "sequence", json!(3)), "operationId", json!(THIRD));
    refused(&post(cx, cx.reader(), web, &skipped)?, 409, "reading_batch_conflict")?;
    let blank = with(&with(&counted, "sequence", json!(2)), "operationId", json!(SECOND));
    refused(
        &post(cx, cx.reader(), web, &with(&blank, "end", json!(10_000_000)))?,
        422,
        "invalid_anchor",
    )
}

/// A lease's release refused in the server's order, then released, then released again to no effect.
fn release(cx: &Context<'_>, path: &str, who: As<'_>, epoch: &str) -> anyhow::Result<()> {
    let at = format!("{path}/{epoch}");
    refused(
        &cx.client.send(Method::DELETE, who, &at, None, &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    refused(
        &cx.client.delete(who, &format!("{path}/NOT-AN-EPOCH"))?,
        422,
        "invalid_reading_batch",
    )?;
    refused(&cx.client.delete(As::Nobody, &at)?, 401, "sign_in_required")?;
    // Another device's lease, or one that isn't, goes nowhere.
    cx.client.delete(who, &format!("{path}/{MISSING}"))?.expect(204)?;
    cx.client.delete(who, &at)?.expect(204)?;
    cx.client.delete(who, &at)?.expect(204)?;
    Ok(())
}

/// The TV's own lease: its cookie first, its place's revision whatever it sends, a batch, and its release.
fn tv_writer(cx: &Context<'_>, display: &str, tv: &str, href: &str, text: &str) -> anyhow::Result<()> {
    let path = format!("{display}/writer");
    let start = json!({"href": href, "offset": 0, "baseRevision": 99});
    for who in [
        As::Nobody,
        As::Cookie("wordperch-display=forged"),
        As::Cookie(UNKNOWN_TV),
        cx.reader(),
    ] {
        refused(&post(cx, who, &path, &start)?, 401, "sign_in_required")?;
    }
    body_refusals(cx, As::Cookie(tv), &Method::POST, &path, 2048, "invalid_reading_batch")?;
    refused(
        &post(cx, As::Cookie(tv), &path, &with(&start, "href", json!("")))?,
        422,
        "invalid_reading_batch",
    )?;
    let lease = post(cx, As::Cookie(tv), &path, &start)?.expect(200)?;
    let epoch = text_of(&lease, "epoch")?;
    let offset = lease.json()?["offset"].as_i64().context("no offset")?;
    let near = after_words(text, offset, 3);
    let batch = json!({"epoch": epoch, "sequence": 1, "end": near, "operationId": SECOND});
    // The reader's own session isn't the TV's.
    refused(
        &post(cx, cx.reader(), display.replace("/display", "").as_str(), &batch)?,
        409,
        "reading_writer_expired",
    )?;
    std::thread::sleep(PAUSE);
    post(cx, As::Cookie(tv), display, &batch)?.expect(200)?;
    for who in [As::Nobody, As::Cookie(UNKNOWN_TV)] {
        refused(
            &cx.client.delete(who, &format!("{path}/{epoch}"))?,
            401,
            "sign_in_required",
        )?;
    }
    release(cx, &path, As::Cookie(tv), &epoch)
}

fn shared(cx: &Context<'_>) -> anyhow::Result<()> {
    let (edition, href, words, tv) = setting(cx)?;
    let device = cx.state.get("lease-tv-id").context("no TV paired")?;
    let web = format!("/api/v2/editions/{edition}/shared-reading");
    let display = "/api/v2/display/session";
    nothing_shared(cx, &web, &tv, &href)?;
    let start = json!({"deviceId": device, "href": href, "offset": 0, "wpm": 2400});
    shared_start_refusals(cx, &web, &start, &edition)?;
    let first = post(cx, cx.reader(), &web, &start)?.expect(200)?;
    let snapshot = first.json()?;
    ensure!(
        snapshot["revision"] == 1 && snapshot["writer"] == "web" && snapshot["playing"] == false,
        "the new session: {snapshot}"
    );
    for (who, path) in [(cx.reader(), web.as_str()), (As::Cookie(&tv), display)] {
        let seen = cx.client.get(who, path)?.expect(200)?;
        ensure!(
            seen.json()?["epoch"] == snapshot["epoch"],
            "the session seen: {}",
            seen.json()?
        );
        texts(cx, who, path, &href)?;
    }
    let epoch = text(snapshot, "epoch")?;
    command_refusals(cx, &web, display, &tv, &epoch)?;
    let mut session = Session {
        cx,
        web: &web,
        display,
        tv: &tv,
        epoch,
        revision: 1,
    };
    session.played(&words)?;
    session.handed_over(&start)?;
    session.ended(&href)
}

/// Before any session: none to read from either side, its text or a command.
fn nothing_shared(cx: &Context<'_>, web: &str, tv: &str, href: &str) -> anyhow::Result<()> {
    let display = "/api/v2/display/session";
    cx.client.get(cx.reader(), web)?.expect(204)?;
    cx.client.get(As::Cookie(tv), display)?.expect(204)?;
    for who in [As::Nobody, As::Cookie("wordperch-reader=forged")] {
        refused(&cx.client.get(who, web)?, 401, "sign_in_required")?;
    }
    for who in [
        As::Nobody,
        As::Cookie("wordperch-display=forged"),
        As::Cookie(UNKNOWN_TV),
        cx.reader(),
    ] {
        refused(&cx.client.get(who, display)?, 401, "sign_in_required")?;
    }
    let command = json!({"epoch": MISSING, "revision": 1, "operationId": FIRST, "action": "play"});
    for (who, path) in [(cx.reader(), web), (As::Cookie(tv), display)] {
        refused(
            &cx.client.get(who, &format!("{path}/text?href={href}"))?,
            404,
            "shared_session_missing",
        )?;
        refused(
            &post(cx, who, &format!("{path}/commands"), &command)?,
            404,
            "shared_session_missing",
        )?;
    }
    // Nothing to stop is no failure.
    cx.client.delete(cx.reader(), web)?.expect(204)?;
    Ok(())
}

/// A session's start refused in the server's order.
fn shared_start_refusals(cx: &Context<'_>, web: &str, start: &Value, edition: &str) -> anyhow::Result<()> {
    body_refusals(cx, cx.reader(), &Method::POST, web, 2048, "invalid_shared_command")?;
    for bad in [
        with(start, "deviceId", json!("NOT-A-TV")),
        with(start, "href", json!("")),
        with(start, "wpm", json!(59)),
        with(start, "wpm", json!(2401)),
    ] {
        refused(&post(cx, cx.reader(), web, &bad)?, 422, "invalid_shared_command")?;
    }
    refused(&post(cx, As::Nobody, web, start)?, 401, "sign_in_required")?;
    refused(
        &post(cx, cx.reader(), &web.replace(edition, MISSING), start)?,
        404,
        "book_not_found",
    )?;
    refused(
        &post(cx, cx.reader(), web, &with(start, "deviceId", json!(MISSING)))?,
        404,
        "display_not_found",
    )?;
    for bad in [
        with(start, "offset", json!(10_000_000)),
        with(start, "offset", json!(-1)),
        with(start, "href", json!("nowhere.xhtml")),
    ] {
        refused(&post(cx, cx.reader(), web, &bad)?, 422, "invalid_anchor")?;
    }
    Ok(())
}

/// The session's text from one side: its section, and no other.
fn texts(cx: &Context<'_>, who: As<'_>, path: &str, href: &str) -> anyhow::Result<()> {
    let found = cx.client.get(who, &format!("{path}/text?href={href}"))?.expect(200)?;
    ensure!(
        found.json()?["href"] == href && found.json()?["text"].is_string() && found.json()?["sha256"].is_string(),
        "the text: {}",
        found.json()?
    );
    let long = "h".repeat(1025);
    for query in ["", "?href=", "?other=1", &format!("?href={long}")] {
        refused(
            &cx.client.get(who, &format!("{path}/text{query}"))?,
            422,
            "invalid_shared_command",
        )?;
    }
    refused(
        &cx.client.get(who, &format!("{path}/text?href=nowhere.xhtml"))?,
        404,
        "shared_session_missing",
    )
}

/// Commands refused before the session is read, then by it.
fn command_refusals(cx: &Context<'_>, web: &str, display: &str, tv: &str, epoch: &str) -> anyhow::Result<()> {
    let play = json!({"epoch": epoch, "revision": 1, "operationId": FIRST, "action": "play"});
    for (who, path) in [
        (cx.reader(), format!("{web}/commands")),
        (As::Cookie(tv), format!("{display}/commands")),
    ] {
        body_refusals(cx, who, &Method::POST, &path, 2048, "invalid_shared_command")?;
        for bad in [
            with(&play, "epoch", json!("NOT-AN-EPOCH")),
            with(&play, "revision", json!(0)),
            with(&play, "action", json!("dance")),
            with(&play, "offset", json!(3)),
            json!({"epoch": epoch, "revision": 1, "operationId": FIRST, "action": "cancel_offer", "observedEnd": 3}),
            json!({"epoch": epoch, "revision": 1, "operationId": FIRST, "action": "pause", "observedEnd": 0}),
            json!({"epoch": epoch, "revision": 1, "operationId": FIRST, "action": "speed"}),
            json!({"epoch": epoch, "revision": 1, "operationId": FIRST, "action": "speed", "wpm": 59}),
            json!({"epoch": epoch, "revision": 1, "operationId": FIRST, "action": "pause", "wpm": 300}),
        ] {
            refused(&post(cx, who, &path, &bad)?, 422, "invalid_shared_command")?;
        }
        for bad in [with(&play, "epoch", json!(MISSING)), with(&play, "revision", json!(2))] {
            refused(&post(cx, who, &path, &bad)?, 409, "shared_writer_conflict")?;
        }
    }
    // The TV doesn't write the session yet.
    refused(
        &post(cx, As::Cookie(tv), &format!("{display}/commands"), &play)?,
        409,
        "shared_writer_conflict",
    )?;
    refused(
        &post(cx, As::Nobody, &format!("{web}/commands"), &play)?,
        401,
        "sign_in_required",
    )?;
    refused(
        &post(cx, As::Cookie(UNKNOWN_TV), &format!("{display}/commands"), &play)?,
        401,
        "sign_in_required",
    )
}

/// One session as the scenario drives it: its epoch and revision now.
struct Session<'a, 'b> {
    cx: &'a Context<'b>,
    web: &'a str,
    display: &'a str,
    tv: &'a str,
    epoch: String,
    revision: i64,
}

impl Session<'_, '_> {
    /// A command from the browser (`tv` false) or the TV, numbered by the session; the reply when it was taken.
    fn send(&mut self, tv: bool, operation: &str, action: &str, extra: &Value) -> anyhow::Result<Reply> {
        let (who, path) = if tv {
            (As::Cookie(self.tv), format!("{}/commands", self.display))
        } else {
            (self.cx.reader(), format!("{}/commands", self.web))
        };
        let mut command = json!({"epoch": self.epoch, "revision": self.revision, "operationId": operation,
            "action": action});
        if let (Some(out), Some(more)) = (command.as_object_mut(), extra.as_object()) {
            out.extend(more.clone());
        }
        let reply = post(self.cx, who, &path, &command)?;
        if reply.status == 200 {
            let snapshot = &reply.json()?["snapshot"];
            self.epoch = text(snapshot, "epoch")?;
            self.revision = snapshot["revision"].as_i64().context("no revision")?;
        }
        Ok(reply)
    }

    /// Playing: a writer lease can't start meanwhile, a heartbeat over many words at once counts nothing, one over a
    /// few after a pause counts them, and the same heartbeat again is answered as before.
    fn played(&mut self, text: &str) -> anyhow::Result<()> {
        // Over many words at once, a heartbeat comes far too soon to count them.
        let last = i64::try_from(text.encode_utf16().count())?;
        let (near, far) = (after_words(text, 0, 3), after_words(text, 0, 80).min(last - 1));
        self.send(false, &op(1), "play", &json!({}))?.expect(200)?;
        let early = json!({"offset": far, "observedEnd": far});
        self.send(false, &op(3), "heartbeat", &early)?.expect(200)?;
        let (edition, href) = self.cx.chapter()?;
        let writer = json!({"href": href, "offset": 0, "baseRevision": place_revision(self.cx, &edition)?});
        refused(
            &post(
                self.cx,
                self.cx.reader(),
                &format!("/api/v2/editions/{edition}/read-ranges/writer"),
                &writer,
            )?,
            409,
            "reading_writer_busy",
        )?;
        refused(
            &self.send(false, &op(2), "play", &json!({}))?,
            409,
            "reading_writer_busy",
        )?;
        std::thread::sleep(PAUSE);
        let counted = json!({"offset": far, "observedEnd": near});
        let replayed = self.revision;
        let heartbeat = self.send(false, &op(4), "heartbeat", &counted)?.expect(200)?;
        ensure!(
            heartbeat.json()?["acceptedRevision"] == replayed + 1,
            "the heartbeat: {}",
            heartbeat.json()?
        );
        // The same operation again: answered as before; with another place, refused.
        self.revision = replayed;
        let again = self.send(false, &op(4), "heartbeat", &counted)?.expect(200)?;
        ensure!(
            again.json()?["acceptedRevision"] == replayed + 1,
            "the replay: {}",
            again.json()?
        );
        refused(
            &self.send(false, &op(4), "heartbeat", &json!({"offset": far}))?,
            409,
            "shared_writer_conflict",
        )?;
        let speed = json!({"offset": far, "wpm": 600});
        self.send(false, &op(5), "speed", &speed)?.expect(200)?;
        Ok(())
    }

    /// The browser offers the session and the TV takes it; while the TV plays it the browser can neither stop it nor
    /// start another; the TV offers it back and the browser takes it. An old epoch is refused.
    fn handed_over(&mut self, start: &Value) -> anyhow::Result<()> {
        let offered = self.send(false, &op(6), "offer", &json!({"offset": 4}))?.expect(200)?;
        ensure!(
            offered.json()?["snapshot"]["pending"] == "tv",
            "the offer: {}",
            offered.json()?
        );
        refused(
            &self.send(false, &op(7), "pause", &json!({"offset": 4}))?,
            409,
            "shared_writer_conflict",
        )?;
        let old = self.epoch.clone();
        let taken = self.send(true, &op(8), "accept", &json!({}))?.expect(200)?;
        ensure!(
            taken.json()?["snapshot"]["writer"] == "tv" && self.epoch != old,
            "the TV's: {}",
            taken.json()?
        );
        let stale = json!({"epoch": old, "revision": self.revision, "operationId": op(9), "action": "pause"});
        refused(
            &post(
                self.cx,
                As::Cookie(self.tv),
                &format!("{}/commands", self.display),
                &stale,
            )?,
            409,
            "shared_writer_conflict",
        )?;
        self.send(true, &op(10), "play", &json!({}))?.expect(200)?;
        refused(
            &self.cx.client.delete(self.cx.reader(), self.web)?,
            409,
            "shared_writer_busy",
        )?;
        refused(
            &post(self.cx, self.cx.reader(), self.web, start)?,
            409,
            "shared_writer_busy",
        )?;
        let next = self.send(true, &op(11), "next", &json!({}))?;
        match next.status {
            200 => {
                let href = text(&next.json()?["snapshot"], "href")?;
                texts(self.cx, As::Cookie(self.tv), self.display, &href)?;
            }
            _ => refused(&next, 422, "invalid_anchor")?,
        }
        self.send(true, &op(12), "pause", &json!({}))?.expect(200)?;
        self.send(true, &op(13), "offer", &json!({}))?.expect(200)?;
        let back = self.send(false, &op(14), "accept", &json!({}))?.expect(200)?;
        ensure!(back.json()?["snapshot"]["writer"] == "web", "back: {}", back.json()?);
        let seen = self.cx.client.get(As::Cookie(self.tv), self.display)?.expect(200)?;
        ensure!(
            seen.json()?["revision"] == self.revision,
            "the TV's view: {}",
            seen.json()?
        );
        Ok(())
    }

    /// The browser stops the session; neither side has one after.
    fn ended(&self, href: &str) -> anyhow::Result<()> {
        refused(
            &self
                .cx
                .client
                .send(Method::DELETE, self.cx.reader(), self.web, None, &[NO_ORIGIN])?,
            403,
            "untrusted_origin",
        )?;
        refused(&self.cx.client.delete(As::Nobody, self.web)?, 401, "sign_in_required")?;
        self.cx.client.delete(self.cx.reader(), self.web)?.expect(204)?;
        nothing_shared(self.cx, self.web, self.tv, href)?;
        let id = self.cx.state.get("lease-tv-id").context("no TV paired")?;
        self.cx
            .client
            .delete(self.cx.reader(), &format!("/api/v2/devices/{id}"))?
            .expect(204)?;
        Ok(())
    }
}

/// The `n`-th operation of the shared session.
fn op(n: u32) -> String {
    format!("4{n:07}-4444-4444-8444-444444444444")
}
