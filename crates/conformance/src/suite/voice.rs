use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::annotations::{pair_tv, signed_out};
use super::{Context, Scenario};
use crate::client::{As, Frame, Talk};
use crate::json::Lookup as _;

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

fn denied(reply: &crate::client::Reply, code: &str, reason: &str) -> anyhow::Result<()> {
    let frames = reply.json()?.at("frames");
    ensure!(
        *frames.at(0) == json!({"type": "denied", "code": code, "reason": reason}) && frames.at(1).at("close") == 1008,
        "refused with {code}: {frames}"
    );
    Ok(())
}

fn closed(reply: &crate::client::Reply, code: u64, reason: &str) -> anyhow::Result<()> {
    let first: &Value = reply.json()?.at("frames").at(0);
    ensure!(
        first.at("close") == code && first.at("reason") == reason,
        "closed {code}: {:?}",
        reply.body
    );
    Ok(())
}

fn refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    let open = [Frame::Text(
        r#"{"type":"open","bookId":"b1","href":"c1.xhtml","offset":0}"#.into(),
    )];
    let foreign = cx.client.websocket(
        cx.reader(),
        LIVE,
        Some("https://elsewhere.example"),
        Talk {
            send: &[],
            frames: 4,
            seconds: 10,
        },
    )?;
    closed(&foreign, 1008, "untrusted_origin")?;
    let bare = cx.client.websocket(
        cx.reader(),
        LIVE,
        Some(""),
        Talk {
            send: &open,
            frames: 4,
            seconds: 10,
        },
    )?;
    closed(&bare, 1008, "untrusted_origin")?;
    let forged = format!("wordperch-reader={}", "A".repeat(43));
    let tv = tv(cx)?;
    for (n, who) in [As::Nobody, As::Cookie(&forged), As::Cookie(&tv), cx.reader()]
        .into_iter()
        .enumerate()
    {
        let reply = cx.client.websocket(
            who,
            LIVE,
            None,
            Talk {
                send: &open,
                frames: 4,
                seconds: 10,
            },
        )?;
        denied(&reply, "sign_in_required", SIGNED_OUT).with_context(|| format!("session {n}"))?;
    }
    cx.client
        .websocket(
            As::Bearer(&format!("wpk_{}", "A".repeat(43))),
            LIVE,
            None,
            Talk {
                send: &[],
                frames: 4,
                seconds: 10,
            },
        )?
        .expect(401)?;
    Ok(())
}
