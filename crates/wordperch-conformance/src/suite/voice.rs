//! Talk (#268, M8 slice 8): whether a reader may talk, and the voice socket's refusals. Rust answers both only with
//! `WORDPERCH_RUST_INTELLIGENCE=on`. No comparison lists Codex (it needs the agent runtime), so no reader has a voice:
//! every session is refused before its first frame, and nothing runs. The whole session is the integration tests'
//! (`wordperch-intelligence/tests/voice.rs`), on the fake engine.

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::annotations::{pair_tv, signed_out};
use super::{Context, Scenario};
use crate::client::{As, Frame};

const AVAILABILITY: &str = "/api/v2/me/voice";
const LIVE: &str = "/api/v2/me/voice/live";
const OFF: &str = "Talking with ChatGPT is off on this server. The owner can turn it on in Admin, AI and X-Ray.";
const SIGNED_OUT: &str = "Connect ChatGPT in Settings, Your AI accounts, then try Talk again.";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a reader is told whether they may talk",
            run: availability,
        },
        Scenario {
            name: "the voice socket refuses a session it can't open",
            run: refusals,
        },
    ]
}

fn availability(cx: &Context<'_>) -> anyhow::Result<()> {
    let reply = cx.client.get(cx.reader(), AVAILABILITY)?.expect(200)?;
    ensure!(
        *reply.json()?
            == json!({"available": false, "account": "ChatGPT", "reason": OFF, "code": "codex_voice_unavailable"}),
        "no voice on this server: {:?}",
        reply.body
    );
    signed_out(cx, &Method::GET, AVAILABILITY, None)?;
    // A paired TV has no reader's cookie, so it never may.
    let tv = tv(cx)?;
    cx.client.get(As::Cookie(&tv), AVAILABILITY)?.expect(401)?;
    cx.client
        .get(As::Bearer(&format!("wpk_{}", "A".repeat(43))), AVAILABILITY)?
        .expect(401)?;
    Ok(())
}

fn tv(cx: &Context<'_>) -> anyhow::Result<String> {
    if cx.state.get("voice-tv").is_none() {
        pair_tv(cx, cx.reader(), "voice-tv", "voice-tv-id")?;
    }
    cx.state.get("voice-tv").context("no TV paired")
}

/// The frames a session got, and that it was refused with `code`: its reason, then a close with the code.
fn denied(reply: &crate::client::Reply, code: &str, reason: &str) -> anyhow::Result<()> {
    let frames = &reply.json()?["frames"];
    ensure!(
        frames[0] == json!({"type": "denied", "code": code, "reason": reason}) && frames[1]["close"] == 1008,
        "refused with {code}: {frames}"
    );
    Ok(())
}

fn closed(reply: &crate::client::Reply, code: u64, reason: &str) -> anyhow::Result<()> {
    let first: &Value = &reply.json()?["frames"][0];
    ensure!(
        first["close"] == code && first["reason"] == reason,
        "closed {code}: {:?}",
        reply.body
    );
    Ok(())
}

fn refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    let open = [Frame::Text(
        r#"{"type":"open","bookId":"b1","href":"c1.xhtml","offset":0}"#.into(),
    )];
    // A page on another site, or none, is closed before anything is read.
    let foreign = cx
        .client
        .websocket(cx.reader(), LIVE, Some("https://elsewhere.example"), &[], 4, 10)?;
    closed(&foreign, 1008, "untrusted_origin")?;
    let bare = cx.client.websocket(cx.reader(), LIVE, Some(""), &open, 4, 10)?;
    closed(&bare, 1008, "untrusted_origin")?;
    // Signed out, forged, a TV's or a reader without a voice: told why, whatever they send.
    let forged = format!("wordperch-reader={}", "A".repeat(43));
    let tv = tv(cx)?;
    for (n, who) in [As::Nobody, As::Cookie(&forged), As::Cookie(&tv), cx.reader()]
        .into_iter()
        .enumerate()
    {
        let reply = cx.client.websocket(who, LIVE, None, &open, 4, 10)?;
        denied(&reply, "sign_in_required", SIGNED_OUT).with_context(|| format!("session {n}"))?;
    }
    // An API key's request is Kotlin's.
    cx.client
        .websocket(As::Bearer(&format!("wpk_{}", "A".repeat(43))), LIVE, None, &[], 4, 10)?
        .expect(401)?;
    Ok(())
}
