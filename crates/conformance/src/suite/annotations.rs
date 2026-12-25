mod highlights;
mod notebook;
mod notes;

use anyhow::Context as _;
use reqwest::Method;
use serde_json::{Value, json};

use super::{Context, Scenario, cookie, refused, text};
use crate::client::{As, NO_ORIGIN};
use crate::json::Lookup as _;
use highlights::{bookmarks, highlights, loans};
use notebook::{notebook, suggestions};
use notes::{deleted_on_a_tv, places, revisions};

const NOTES: &str = "/api/v2/notes";
const FAR: i64 = 99_999_999_999;
const MISSING: &str = "00000000-0000-4000-8000-000000000000";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a TV pairs for the notebook",
            run: pair,
        },
        Scenario {
            name: "notes change, keep their revisions and go back",
            run: revisions,
        },
        Scenario {
            name: "notes leave their passage and find another",
            run: places,
        },
        Scenario {
            name: "a paired TV deletes a note",
            run: deleted_on_a_tv,
        },
        Scenario {
            name: "the notebook suggests merges and tags",
            run: suggestions,
        },
        Scenario {
            name: "the notebook pages and grades flashcards",
            run: notebook,
        },
        Scenario {
            name: "highlights are searched and exported",
            run: highlights,
        },
        Scenario {
            name: "bookmarks and drafts go",
            run: bookmarks,
        },
        Scenario {
            name: "loans are renewed, returned and recalled",
            run: loans,
        },
        Scenario {
            name: "the notebook's TV goes",
            run: unpair,
        },
    ]
}

fn tv(cx: &Context<'_>) -> anyhow::Result<String> {
    cx.state
        .get("notes-tv")
        .context("no TV paired for the notebook scenarios")
}

fn pair(cx: &Context<'_>) -> anyhow::Result<()> {
    pair_tv(cx, cx.reader(), "notes-tv", "notes-tv-id")
}

pub(super) fn pair_tv(
    cx: &Context<'_>,
    reader: As<'_>,
    cookie_key: &'static str,
    id_key: &'static str,
) -> anyhow::Result<()> {
    cx.pace("display-pairing", 4)?;
    let pending = cx
        .client
        .post(
            As::Nobody,
            "/api/v2/pairings",
            &json!({"name": "Study TV", "apiMajor": 2}),
        )?
        .expect(201)?;
    let body = pending.json()?;
    let (id, code, proof) = (text(body, "id")?, text(body, "code")?, text(body, "proof")?);
    cx.client
        .post(reader, "/api/v2/pairings/review", &json!({"code": code}))?
        .expect(200)?;
    cx.client
        .post(
            reader,
            &format!("/api/v2/pairings/{id}/approve"),
            &json!({"code": code}),
        )?
        .expect(204)?;
    let exchanged = cx
        .client
        .post(
            As::Nobody,
            &format!("/api/v2/pairings/{id}/exchange"),
            &json!({"proof": proof}),
        )?
        .expect(200)?;
    cx.state.set(cookie_key, cookie(&exchanged, "wordperch-display")?);
    cx.state.set(id_key, id);
    Ok(())
}

fn unpair(cx: &Context<'_>) -> anyhow::Result<()> {
    let id = cx.state.get("notes-tv-id").context("no TV paired")?;
    cx.client
        .delete(cx.reader(), &format!("/api/v2/devices/{id}"))?
        .expect(204)?;
    refused(
        &cx.client.get(As::Cookie(&tv(cx)?), "/api/v2/display/notebook")?,
        401,
        "sign_in_required",
    )
}

pub(super) fn signed_out(cx: &Context<'_>, method: &Method, path: &str, body: Option<&Value>) -> anyhow::Result<()> {
    let name = if path.starts_with("/api/v2/display/") {
        "wordperch-display"
    } else {
        "wordperch-reader"
    };
    for who in [
        As::Nobody,
        As::Cookie(&format!("{name}=forged")),
        As::Cookie(&format!("{name}=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA")),
    ] {
        refused(
            &cx.client.send(method.clone(), who, path, body, &[])?,
            401,
            "sign_in_required",
        )?;
    }
    Ok(())
}

pub(super) fn untrusted(cx: &Context<'_>, method: Method, path: &str, body: Option<&Value>) -> anyhow::Result<()> {
    refused(
        &cx.client.send(method, cx.reader(), path, body, &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )
}

fn note(cx: &Context<'_>, start: i32, end: i32, quote: &str, body: &str) -> anyhow::Result<Value> {
    let (_, href) = cx.chapter()?;
    let made: u64 = cx.state.get("notes-made").and_then(|n| n.parse().ok()).unwrap_or(0) + 1;
    cx.state.set("notes-made", made.to_string());
    let id = format!("00000000-0000-4000-8000-{:012x}", 0xffff - made);
    let made = cx
        .client
        .post(
            cx.reader(),
            &format!("/api/v2/books/{}/notes", cx.book),
            &json!({"id": id, "href": href, "start": start, "end": end, "quote": quote, "body": body}),
        )?
        .expect(201)?;
    Ok(made.json()?.clone())
}

fn delete_note(cx: &Context<'_>, id: &str) -> anyhow::Result<()> {
    cx.client.delete(cx.reader(), &format!("{NOTES}/{id}"))?.expect(204)?;
    Ok(())
}

fn revision(note: &Value) -> i64 {
    note.at("revision").as_i64().unwrap_or_default()
}
