use anyhow::{Context as _, ensure};
use serde_json::json;

use super::Booth;
use crate::json::Lookup as _;

pub(super) fn unread(booth: &Booth<'_>) -> anyhow::Result<()> {
    let (edition, _) = booth.cx.chapter()?;
    let manifest = booth
        .client
        .get(booth.cx.reader(), &format!("/api/v2/editions/{edition}/manifest"))?
        .expect(200)?;
    let last = manifest
        .json()?
        .at("blocks")
        .as_array()
        .and_then(|blocks| blocks.last())
        .context("the book has no text")?;
    let mut open = booth.open.clone();
    let fields = open.as_object_mut().context("no opening")?;
    fields.insert("href".into(), last.at("href").clone());
    fields.insert("offset".into(), last.at("start").clone());
    let talk = booth.say(&open, 4)?;
    let first = talk.json()?.at("frames").at(0);
    ensure!(
        *first == json!({"type": "connected"}),
        "a page the reader hasn't turned yet stopped the talk: {first}"
    );
    Ok(())
}
