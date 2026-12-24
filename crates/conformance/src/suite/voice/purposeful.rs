use anyhow::ensure;
use serde_json::{Value, json};

use super::{AVAILABILITY, Booth, LIVE};
use crate::client::{Frame, Talk};
use crate::json::Lookup as _;

pub(super) fn purposeful(booth: &Booth<'_>) -> anyhow::Result<()> {
    let reader = booth.cx.reader();
    let purposes = json!(["catchUp", "remember"]);
    let agent = booth.agent()?;
    ensure!(
        *agent.at("purposes") == purposes && agent.at("speaksFirst") == true,
        "{agent}"
    );
    let plain = booth.client.get(reader, AVAILABILITY)?.expect(200)?;
    ensure!(plain.json()?.get("purposes").is_none(), "{:?}", plain.body);
    let asked = format!("{AVAILABILITY}?book={}", booth.cx.book);
    let about = booth.client.get(reader, &asked)?.expect(200)?;
    let about = about.json()?;
    let starts = about.get("purposes").is_some();
    ensure!(
        !starts || *about.at("purposes") == purposes && about.at("speaksFirst") == true,
        "{about}"
    );
    let open = |purpose: Value| {
        let mut open = booth.open.clone();
        if let Some(fields) = open.as_object_mut() {
            fields.insert("numbered".into(), json!(true));
            fields.insert("live".into(), json!(true));
            fields.insert("offset".into(), json!(1));
            fields.insert("purpose".into(), purpose);
        }
        open
    };
    let first = |open: &Value| -> anyhow::Result<Value> {
        let send = [Frame::Text(open.to_string())];
        let talk = Talk {
            send: &send,
            frames: 4,
            seconds: 5,
        };
        let reply = booth.client.websocket(reader, LIVE, None, talk)?;
        Ok(reply.json()?.at("frames").clone())
    };
    let before = booth.server.asked().len();
    let unknown = first(&open(json!("quiz")))?;
    ensure!(unknown.at(0).at("code") == "voice_purpose_unknown", "{unknown}");
    ensure!(booth.server.asked().len() == before, "a refused call reached the voice");
    let frames = first(&open(json!("catchUp")))?;
    if starts {
        let connected = frames.at(0);
        ensure!(
            connected.at("purpose") == "catchUp" && connected.at("speaksFirst") == true,
            "{frames}"
        );
        ensure!(
            !frames.to_string().contains("tapped"),
            "the opening line was shown: {frames}"
        );
    } else {
        ensure!(frames.at(0).at("code") == "nothing_read_yet", "{frames}");
        ensure!(booth.server.asked().len() == before, "a refused call reached the voice");
    }
    Ok(())
}
