use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use wordperch_testkit::voice::checks::{WORDS, speech};

use super::super::annotations::signed_out;
use super::super::{refused, text};
use super::{Booth, DONE, LIVE};
use crate::client::{As, Frame, Talk};
use crate::json::Lookup as _;

pub(super) fn kept(booth: &Booth<'_>) -> anyhow::Result<()> {
    let reader = booth.cx.reader();
    let agent = booth.agent()?;
    ensure!(agent.at("allowed") == true && agent.at("saves") == false, "{agent}");
    let mut open = booth.open.clone();
    let mut set = |name: &str, value: Value| {
        if let Some(fields) = open.as_object_mut() {
            fields.insert(name.to_owned(), value);
        }
        open.clone()
    };
    set("numbered", json!(true));
    set("live", json!(true));
    let asked = set("saves", json!(true));
    let first = booth.say(&asked, 4)?.json()?.at("frames").at(0).clone();
    ensure!(
        first.at("code") == "voice_consent_required",
        "an agreement from before anything was saved was used: {first}"
    );
    let destination = text(&agent, "destination")?;
    let told = json!({"allowed": true, "destination": destination, "chosen": true, "voice": "bass", "saves": true});
    booth.change(&told)?.expect(200)?;
    ensure!(booth.agent()?.at("saves") == true, "the agreement wasn't kept");
    let talk = booth.say(&asked, 2)?;
    let frames = talk.json()?.at("frames");
    ensure!(frames.at(0).at("saves") == true, "{frames}");
    ensure!(frames.at(1).at("type") == "saved", "{frames}");
    let thread = text(frames.at(1), "thread")?;
    let chat = format!("/api/v2/me/ai/threads/{thread}");
    let page = booth.client.get(reader, &chat)?.expect(200)?;
    let line = page.json()?.at("messages").at(0);
    ensure!(
        line.at("role") == "reader" && line.at("parts").at(0).at("text") == WORDS,
        "{line}"
    );
    let again = booth.say(&set("thread", json!(thread)), 1)?;
    let first = again.json()?.at("frames").at(0);
    ensure!(first.at("type") == "connected", "{first}");
    let lost = booth.say(&set("thread", json!("nobody")), 4)?;
    let first = lost.json()?.at("frames").at(0);
    ensure!(first.at("code") == "ai_thread_not_found", "{first}");
    booth.client.delete(reader, &chat)?.expect(204)?;
    Ok(())
}

pub(super) fn saved(booth: &Booth<'_>) -> anyhow::Result<()> {
    let reader = booth.cx.reader();
    let mut open = booth.open.clone();
    if let Some(fields) = open.as_object_mut() {
        fields.insert("numbered".into(), json!(true));
        fields.insert("tracked".into(), json!(true));
        fields.insert("actions".into(), json!(["bookmark"]));
    }
    let send = [
        Frame::Text(open.to_string()),
        Frame::Text(json!({"type": "listen"}).to_string()),
        Frame::Binary(speech("Please bookmark this page.", true)),
    ];
    let talk = Talk {
        send: &send,
        frames: 40,
        seconds: 5,
    };
    let reply = booth.client.websocket(reader, LIVE, None, talk)?;
    let frames = reply.json()?.at("frames");
    let outcome = frames
        .as_array()
        .and_then(|frames| frames.iter().find(|frame| *frame.at("type") == "outcome"))
        .with_context(|| format!("nothing was saved: {frames}"))?;
    ensure!(
        outcome.at("state") == "saved" && outcome.at("undo") == true,
        "{outcome}"
    );
    let path = format!("{DONE}/{}", text(outcome, "id")?);
    let found = booth.client.get(reader, &path)?.expect(200)?;
    let found = found.json()?;
    ensure!(
        found.at("action") == "bookmark" && found.at("undoable") == true && found.at("undone") == false,
        "{found}"
    );
    let other = booth
        .cx
        .state
        .get("other")
        .context("the admission scenario admitted no second reader")?;
    let other = As::Cookie(&other);
    refused(&booth.client.get(other, &path)?, 404, "voice_action_not_found")?;
    refused(&booth.client.delete(other, &path)?, 404, "voice_action_not_found")?;
    signed_out(booth.cx, &Method::DELETE, &path, None)?;
    for turn in ["first", "repeated"] {
        let undone = booth.client.delete(reader, &path)?.expect(200)?;
        let undone = undone.json()?;
        ensure!(
            undone.at("undone") == true && undone.at("undoable") == false,
            "{turn}: {undone}"
        );
    }
    Ok(())
}
