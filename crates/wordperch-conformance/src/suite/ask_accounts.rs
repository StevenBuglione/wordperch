//! Ask, Word, X-Ray and a conversation with a reader's own account (#268, M8 slice 7b, part 2): the model menu lists
//! it, each step resolves it, and each run stops at the reader's own refusal. Rust answers them only with
//! `WORDPERCH_RUST_INTELLIGENCE=on`.
//!
//! Only stand-ins: the owner turns on readers' OpenRouter through OpenCode, the reader's key is checked against
//! `tests/integration/router.py`, and the reader never accepts free models' terms, so every run is refused before
//! anything is sent and no agent program or engine is reached. An answer falls back to the book's own; a
//! conversation's strict Ask fails. X-Ray's offer is sealed with each server's own key, so its proof is masked.

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::ai_accounts::{begin, complete, key, owner_change};
use super::{Context, Scenario, refused, text};

const ACCOUNT: &str = "account:openrouter";
const SETTINGS: &str = "/api/v2/me/intelligence";
const THREADS: &str = "/api/v2/me/ai/threads";

fn operation(n: u8) -> String {
    format!("5eedd100-0000-4000-8000-0000000000{n:02}")
}

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a reader's account is listed and refused before a model is asked",
            run: refused_runs,
        },
        Scenario {
            name: "X-Ray offers to describe someone with the reader's account",
            run: offered,
        },
    ]
}

/// The reader's settings with `tasks` changed, written over the revision they hold.
fn set_tasks(cx: &Context<'_>, tasks: &Value) -> anyhow::Result<()> {
    let state = cx.client.get(cx.reader(), SETTINGS)?.expect(200)?;
    let state = state.json()?;
    let mut settings = state["settings"].clone();
    settings["tasks"] = tasks.clone();
    cx.client
        .send(
            Method::PATCH,
            cx.reader(),
            SETTINGS,
            Some(&json!({"revision": state["revision"], "settings": settings})),
            &[],
        )?
        .expect(200)?;
    Ok(())
}

fn connect(cx: &Context<'_>) -> anyhow::Result<()> {
    owner_change(cx, true)?;
    let flow = begin(cx)?;
    complete(cx, &flow, &key("5e"))?.expect(200)?;
    Ok(())
}

fn disconnect(cx: &Context<'_>) -> anyhow::Result<()> {
    cx.client.delete(cx.reader(), "/api/v2/me/ai/openrouter")?.expect(200)?;
    owner_change(cx, false)
}

fn refused_runs(cx: &Context<'_>) -> anyhow::Result<()> {
    owner_change(cx, true)?;
    // Signed out, the account is listed but can't answer: Ask falls back to the book.
    cx.client.get(cx.reader(), "/api/v2/me/ai/models")?.expect(200)?;
    let ask = format!("/api/v2/books/{}/ask", cx.book);
    let question = json!({"question": "Who is Mara?", "choice": ACCOUNT, "operationId": operation(1)});
    cx.client.post(cx.reader(), &ask, &question)?.expect(200)?;
    connect(cx)?;
    let menu = cx.client.get(cx.reader(), "/api/v2/me/ai/models")?.expect(200)?;
    ensure!(menu.json()?.to_string().contains(ACCOUNT), "{:?}", menu.body);
    for (n, body) in [
        (2, json!({"question": "Who is Mara?", "choice": ACCOUNT})),
        (
            3,
            json!({"question": "Who is with Mara in chapter 1?", "choice": ACCOUNT}),
        ),
        (
            4,
            json!({"question": "Who is Mara?", "choice": ACCOUNT, "model": "synthetic/other"}),
        ),
    ] {
        let mut body = body;
        body["operationId"] = json!(operation(n));
        cx.client.post(cx.reader(), &ask, &body)?.expect(200)?;
    }
    // A model the route can't take is compared as each server answers it.
    cx.client.post(
        cx.reader(),
        &ask,
        &json!({"question": "Who is Mara?", "choice": ACCOUNT, "model": "not a model"}),
    )?;
    explain(cx, &ask)?;
    // A model the route doesn't accept, and a provider the reader has no account with.
    refused(
        &cx.client.post(
            cx.reader(),
            &ask,
            &json!({"question": "Who is Mara?", "choice": "account:claude"}),
        )?,
        409,
        "intelligence_account_required",
    )?;
    let word = format!("/api/v2/books/{}/word", cx.book);
    cx.client
        .post(
            cx.reader(),
            &word,
            &json!({"word": "Mara", "choice": ACCOUNT, "define": true, "operationId": operation(5)}),
        )?
        .expect(200)?;
    conversation(cx)?;
    disconnect(cx)
}

/// A highlight explained with the account: one passage, refused like the rest.
fn explain(cx: &Context<'_>, ask: &str) -> anyhow::Result<()> {
    let (_, href) = cx.chapter()?;
    let id = "5eedd100-0000-4000-8000-0000000000e1";
    cx.client
        .post(
            cx.reader(),
            &format!("/api/v2/books/{}/notes", cx.book),
            &json!({"id": id, "href": href, "start": 0, "end": 24, "quote": "Mara", "body": "Who is she?"}),
        )?
        .expect(201)?;
    cx.client
        .post(
            cx.reader(),
            ask,
            &json!({"question": "What does this mean?", "noteId": id, "choice": ACCOUNT, "operationId": operation(10)}),
        )?
        .expect(200)?;
    cx.client
        .delete(cx.reader(), &format!("/api/v2/notes/{id}"))?
        .expect(204)?;
    Ok(())
}

/// A conversation's Ask is strict: the refusal is its answer.
fn conversation(cx: &Context<'_>) -> anyhow::Result<()> {
    let thread = cx
        .client
        .post(cx.reader(), THREADS, &json!({"mode": "ask", "book": cx.book}))?
        .expect(200)?;
    let id = text(thread.json()?, "id")?;
    let message = json!({"text": "Who is Mara?", "operationId": operation(6), "choice": {"account": ACCOUNT}});
    cx.client
        .post(cx.reader(), &format!("{THREADS}/{id}/messages"), &message)?
        .expect(200)?;
    let quiet = cx.client.unrecorded()?;
    let mut answered = false;
    for _ in 0..100 {
        let page = quiet.get(cx.reader(), &format!("{THREADS}/{id}"))?.expect(200)?;
        if page.json()?["messages"].as_array().is_some_and(|m| m.len() >= 2) {
            answered = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    ensure!(answered, "conversation {id} was never answered");
    cx.client.get(cx.reader(), &format!("{THREADS}/{id}"))?.expect(200)?;
    cx.client.delete(cx.reader(), &format!("{THREADS}/{id}"))?.expect(204)?;
    Ok(())
}

fn offered(cx: &Context<'_>) -> anyhow::Result<()> {
    connect(cx)?;
    set_tasks(cx, &json!({"xray": ACCOUNT}))?;
    let path = format!("/api/v2/books/{}/xray/person", cx.book);
    let mara = cx.client.get(cx.reader(), &format!("{path}?name=Mara"))?.expect(200)?;
    let offer = mara.json()?["offer"].clone();
    ensure!(offer["model"].is_string(), "an offer is made: {:?}", mara.body);
    // Nobody is counted, so nobody is offered.
    cx.client
        .get(cx.reader(), &format!("{path}?name=Nobody%20Here"))?
        .expect(200)?;
    let mut forged = offer.clone();
    forged["model"] = json!("synthetic/other");
    refused(
        &cx.client.post(
            cx.reader(),
            &path,
            &json!({"name": "Mara", "offer": forged, "operationId": operation(7)}),
        )?,
        409,
        "intelligence_conflict",
    )?;
    // Another name than the one offered.
    refused(
        &cx.client.post(
            cx.reader(),
            &path,
            &json!({"name": "Jory", "offer": offer, "operationId": operation(8)}),
        )?,
        409,
        "intelligence_conflict",
    )?;
    let described = cx
        .client
        .post(
            cx.reader(),
            &path,
            &json!({"name": "Mara", "offer": offer, "operationId": operation(9)}),
        )?
        .expect(200)?;
    ensure!(described.json()?["offer"].is_null(), "{:?}", described.body);
    set_tasks(cx, &json!({}))?;
    disconnect(cx).context("signing out")
}
