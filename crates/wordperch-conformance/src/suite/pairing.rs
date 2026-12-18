//! A TV pairs with a reader's account: it asks for a code, the reader reviews and approves it, the TV exchanges its
//! proof for a display session; then the reader removes it, or the TV signs itself out, or it gives up the code.

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::{Context, Scenario, cookie, refused, text};
use crate::client::{As, NO_ORIGIN, Reply};

const PAIRINGS: &str = "/api/v2/pairings";

/// The pairing-bucket requests the scenario makes, with room to spare.
const REQUESTS: u32 = 40;

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![Scenario {
        name: "a TV pairs, then goes",
        run: pairing,
    }]
}

/// Run last. A paired TV's pairing row stays for Kotlin's two-minute replay window and goes when the next TV asks to
/// pair after it; whether a late one has gone by the end would depend on each server's pace. Once the window of the
/// last pairing has passed, a TV asks and gives up, so both servers clear every pairing that has ended.
pub(super) fn cleared_scenario() -> Scenario {
    Scenario {
        name: "pairings past their replay window are cleared",
        run: cleared,
    }
}

fn cleared(cx: &Context<'_>) -> anyhow::Result<()> {
    // The window ends 120 whole seconds after the exchange's second.
    let window = std::time::Duration::from_secs(122);
    if let Some(wait) = cx.client.since_exchange().and_then(|d| window.checked_sub(d)) {
        std::thread::sleep(wait);
    }
    cx.pace("display-pairing", 2)?;
    let tv = request(cx, "Last TV")?;
    cx.client
        .post(
            As::Nobody,
            &format!("{PAIRINGS}/{}/cancel", tv.id),
            &json!({"proof": tv.proof}),
        )?
        .expect(204)?;
    Ok(())
}

/// What a TV is given when it asks to pair.
struct Pending {
    id: String,
    code: String,
    proof: String,
}

fn request(cx: &Context<'_>, name: &str) -> anyhow::Result<Pending> {
    let reply = cx
        .client
        .post(As::Nobody, PAIRINGS, &json!({"name": name, "apiMajor": 2}))?
        .expect(201)?;
    let body = reply.json()?;
    Ok(Pending {
        id: text(body, "id")?,
        code: text(body, "code")?,
        proof: text(body, "proof")?,
    })
}

fn review(cx: &Context<'_>, code: &str) -> anyhow::Result<Reply> {
    cx.client
        .post(cx.reader(), &format!("{PAIRINGS}/review"), &json!({"code": code}))
}

fn approve(cx: &Context<'_>, tv: &Pending) -> anyhow::Result<Reply> {
    cx.client.post(
        cx.reader(),
        &format!("{PAIRINGS}/{}/approve", tv.id),
        &json!({"code": tv.code}),
    )
}

fn exchange(cx: &Context<'_>, tv: &Pending) -> anyhow::Result<Reply> {
    cx.client.post(
        As::Nobody,
        &format!("{PAIRINGS}/{}/exchange", tv.id),
        &json!({"proof": tv.proof}),
    )
}

fn pairing(cx: &Context<'_>) -> anyhow::Result<()> {
    cx.pace("display-pairing", REQUESTS)?;
    refusals(cx)?;
    removed_by_the_reader(cx)?;
    signed_out_by_the_tv(cx)?;
    given_up(cx)
}

fn refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    let tv = json!({"name": "Living room TV", "apiMajor": 2});
    refused(
        &cx.client
            .send(Method::POST, As::Nobody, PAIRINGS, Some(&tv), &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    refused(
        &cx.client
            .post(As::Nobody, PAIRINGS, &json!({"name": "Old TV", "apiMajor": 1}))?,
        426,
        "display_client_incompatible",
    )?;
    for name in ["", " ", "Line\nbreak", &"x".repeat(65)] {
        refused(
            &cx.client.post(As::Nobody, PAIRINGS, &json!({"name": name}))?,
            422,
            "invalid_display_request",
        )?;
    }
    refused(
        &cx.client.post_raw(As::Nobody, PAIRINGS, "application/json", b"{")?,
        400,
        "invalid_display_request",
    )?;
    refused(
        &cx.client
            .post_raw(As::Nobody, PAIRINGS, "text/plain", tv.to_string().as_bytes())?,
        415,
        "expected_json",
    )?;
    Ok(())
}

fn removed_by_the_reader(cx: &Context<'_>) -> anyhow::Result<()> {
    let tv = request(cx, "Living room TV")?;
    ensure!(tv.code.len() == 8 && tv.proof.len() == 43, "unexpected pairing shape");
    // Reviewing needs the reader, a code in form, and a code that is pending.
    refused(
        &cx.client
            .post(As::Nobody, &format!("{PAIRINGS}/review"), &json!({"code": tv.code}))?,
        401,
        "sign_in_required",
    )?;
    refused(&review(cx, "bad")?, 422, "invalid_display_request")?;
    refused(&review(cx, "BBBBBBBB")?, 404, "display_pairing_invalid")?;
    let candidate = review(cx, &tv.code)?.expect(200)?;
    ensure!(
        candidate.json()?["id"] == Value::String(tv.id.clone()) && candidate.json()?["name"] == "Living room TV",
        "review found {}",
        candidate.json()?
    );
    // The TV can't have a session until the reader approves.
    refused(&exchange(cx, &tv)?, 409, "display_pairing_pending")?;
    refused(
        &cx.client.post(
            As::Nobody,
            &format!("{PAIRINGS}/{}/exchange", tv.id),
            &json!({"proof": "short"}),
        )?,
        422,
        "invalid_display_request",
    )?;
    refused(
        &cx.client.post(
            cx.reader(),
            &format!("{PAIRINGS}/not-a-pairing/approve"),
            &json!({"code": tv.code}),
        )?,
        422,
        "invalid_display_request",
    )?;
    approve(cx, &tv)?.expect(204)?;
    // Approved, it is no longer offered for review.
    refused(&review(cx, &tv.code)?, 404, "display_pairing_invalid")?;
    let first = exchange(cx, &tv)?.expect(200)?;
    let first_cookie = cookie(&first, "wordperch-display")?;
    ensure!(
        first.json()?["id"] == Value::String(tv.id.clone()),
        "the TV became {}",
        first.json()?
    );
    // A TV that lost the answer asks again: the same device, a new session that replaces the first.
    let again = exchange(cx, &tv)?.expect(200)?;
    let display = cookie(&again, "wordperch-display")?;
    ensure!(
        again.json()?["id"] == first.json()?["id"],
        "a replay made another device"
    );
    refused(
        &cx.client.get(As::Cookie(&first_cookie), "/api/v2/display")?,
        401,
        "sign_in_required",
    )?;
    let me = cx.client.get(As::Cookie(&display), "/api/v2/display")?.expect(200)?;
    ensure!(
        me.json()?["id"] == Value::String(tv.id.clone()),
        "the TV sees {}",
        me.json()?
    );
    let devices = cx.client.get(cx.reader(), "/api/v2/devices")?.expect(200)?;
    let listed = devices
        .json()?
        .as_array()
        .context("devices isn't a list")?
        .iter()
        .any(|d| d["id"] == Value::String(tv.id.clone()));
    ensure!(listed, "the TV isn't listed: {}", devices.json()?);
    let device = format!("/api/v2/devices/{}", tv.id);
    refused(
        &cx.client
            .send(Method::DELETE, cx.reader(), &device, None, &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    cx.client.delete(cx.reader(), &device)?.expect(204)?;
    refused(&cx.client.delete(cx.reader(), &device)?, 404, "display_not_found")?;
    refused(
        &cx.client.get(As::Cookie(&display), "/api/v2/display")?,
        401,
        "sign_in_required",
    )?;
    // Its pairing went with it: no way back through the replay window.
    refused(&exchange(cx, &tv)?, 404, "display_pairing_invalid")?;
    Ok(())
}

fn signed_out_by_the_tv(cx: &Context<'_>) -> anyhow::Result<()> {
    let tv = request(cx, "Kitchen TV")?;
    review(cx, &tv.code)?.expect(200)?;
    approve(cx, &tv)?.expect(204)?;
    let display = cookie(&exchange(cx, &tv)?.expect(200)?, "wordperch-display")?;
    refused(
        &cx.client.send(
            Method::DELETE,
            As::Cookie(&display),
            "/api/v2/display",
            None,
            &[NO_ORIGIN],
        )?,
        403,
        "untrusted_origin",
    )?;
    let gone = cx
        .client
        .send(Method::DELETE, As::Cookie(&display), "/api/v2/display", None, &[])?
        .expect(204)?;
    ensure!(
        gone.cookie("wordperch-display").as_deref() == Some("wordperch-display="),
        "signing the TV out didn't clear its cookie: {:?}",
        gone.header_values("set-cookie")
    );
    refused(
        &cx.client.get(As::Cookie(&display), "/api/v2/display")?,
        401,
        "sign_in_required",
    )?;
    let devices = cx.client.get(cx.reader(), "/api/v2/devices")?.expect(200)?;
    ensure!(
        devices.json()?.as_array().is_some_and(Vec::is_empty),
        "a TV is still listed: {}",
        devices.json()?
    );
    // With no session it still clears the cookie.
    cx.client
        .send(Method::DELETE, As::Nobody, "/api/v2/display", None, &[])?
        .expect(204)?;
    Ok(())
}

fn given_up(cx: &Context<'_>) -> anyhow::Result<()> {
    let tv = request(cx, "Bedroom TV")?;
    let cancel = format!("{PAIRINGS}/{}/cancel", tv.id);
    refused(
        &cx.client.post(As::Nobody, &cancel, &json!({"proof": "short"}))?,
        422,
        "invalid_display_request",
    )?;
    cx.client
        .post(As::Nobody, &cancel, &json!({"proof": tv.proof}))?
        .expect(204)?;
    refused(&review(cx, &tv.code)?, 404, "display_pairing_invalid")?;
    refused(&exchange(cx, &tv)?, 404, "display_pairing_invalid")?;
    Ok(())
}
