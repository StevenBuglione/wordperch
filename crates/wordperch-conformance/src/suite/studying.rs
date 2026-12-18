//! Study (#268, M8 slice 7b): a recap, a quiz and a highlight explained, a request prepared, run, read again and
//! cancelled, and the reader's model settings, for the reader and their paired TV. Rust answers them only with
//! `WORDPERCH_RUST_INTELLIGENCE=on`; a ticket's state and cancel count in the pairing bucket either way.
//!
//! No model is set up and no reader has an AI account (these run before `ai_accounts`), so every page is built from
//! the passages: a recap or an explanation has nothing to keep, and a quiz keeps its round in `reader_study`. The
//! reader has read the book's one chapter.

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::ai_accounts::{begin, complete, key, owner_change};
use super::annotations::{pair_tv, signed_out, untrusted};
use super::{Context, Scenario, refused, text};
use crate::client::{As, Reply};

const MISSING: &str = "00000000-0000-4000-8000-000000000000";
const ACCOUNT: &str = "account:openrouter";
const SETTINGS: &str = "/api/v2/me/intelligence";

fn seeded(n: u8) -> String {
    format!("5eedd200-0000-4000-8000-0000000000{n:02}")
}

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "Study recaps, explains and quizzes from what was read",
            run: study,
        },
        Scenario {
            name: "a prepared study request runs once and is read again",
            run: tickets,
        },
        Scenario {
            name: "the reader's model settings, read and changed",
            run: settings,
        },
    ]
}

/// The lines of a study stream, which must have ended with a page.
fn lines(reply: &Reply) -> anyhow::Result<&Vec<Value>> {
    let lines = reply.json()?["lines"].as_array().context("not a stream")?;
    ensure!(!lines.is_empty(), "an empty stream: {:?}", reply.body);
    Ok(lines)
}

fn last(reply: &Reply) -> anyhow::Result<Value> {
    lines(reply)?.last().cloned().context("an empty stream")
}

fn study(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = format!("/api/v2/books/{}/study", cx.book);
    for body in [
        json!({}),
        json!({"mode": "recap", "depth": "quick"}),
        json!({"mode": "recap", "depth": "deep", "from": 1}),
        json!({"mode": "recap", "person": "Mara"}),
        json!({"mode": "recap", "chapter": 9}),
        json!({"mode": "progress"}),
        json!({"mode": "recap", "choice": "auto"}),
    ] {
        cx.client.post_stream(cx.reader(), &path, &body, 20)?.expect(200)?;
    }
    explain(cx, &path)?;
    quiz(cx, &path)?;
    for (body, status, code) in [
        (json!({"compareTo": seeded(1)}), 409, "intelligence_conflict"),
        (json!({"choice": ACCOUNT}), 409, "intelligence_account_required"),
        (json!({"choice": "ollama"}), 403, "provider_grant_required"),
    ] {
        refused(&cx.client.post(cx.reader(), &path, &body)?, status, code)?;
    }
    refused(
        &cx.client
            .post(cx.reader(), &format!("/api/v2/books/{MISSING}/study"), &json!({}))?,
        404,
        "book_not_found",
    )?;
    untrusted(cx, Method::POST, &path, Some(&json!({})))?;
    signed_out(cx, &Method::POST, &path, Some(&json!({})))?;
    Ok(())
}

/// A highlight explained through each lens, then left as it was.
fn explain(cx: &Context<'_>, path: &str) -> anyhow::Result<()> {
    let (_, href) = cx.chapter()?;
    let id = seeded(90);
    cx.client
        .post(
            cx.reader(),
            &format!("/api/v2/books/{}/notes", cx.book),
            &json!({"id": id, "href": href, "start": 0, "end": 24, "quote": "Mara", "body": "Who is she?"}),
        )?
        .expect(201)?;
    for lens in ["meaning", "simple", "context", "people"] {
        let body = json!({"mode": "explain", "noteId": id, "lens": lens});
        cx.client.post_stream(cx.reader(), path, &body, 20)?.expect(200)?;
    }
    cx.client
        .delete(cx.reader(), &format!("/api/v2/notes/{id}"))?
        .expect(204)?;
    Ok(())
}

/// A quiz: started, resumed, answered to the end, then asked about again.
fn quiz(cx: &Context<'_>, path: &str) -> anyhow::Result<()> {
    let started = cx
        .client
        .post_stream(
            cx.reader(),
            path,
            &json!({"mode": "quiz", "count": 3, "restart": true}),
            20,
        )?
        .expect(200)?;
    let page = last(&started)?;
    cx.client
        .post_stream(cx.reader(), path, &json!({"mode": "quiz", "count": 3}), 20)?
        .expect(200)?;
    let session = page["session"].clone();
    let questions = page["questions"].as_array().cloned().unwrap_or_default();
    for (index, question) in questions.iter().enumerate() {
        let body = json!({"mode": "grade", "session": session, "index": index, "picks": question["correct"]});
        cx.client.post_stream(cx.reader(), path, &body, 20)?.expect(200)?;
    }
    let again = json!({"mode": "grade", "session": session, "index": 0, "picks": [0]});
    cx.client.post_stream(cx.reader(), path, &again, 20)?.expect(200)?;
    cx.client
        .post_stream(cx.reader(), path, &json!({"mode": "progress"}), 20)?
        .expect(200)?;
    Ok(())
}

fn prepared(cx: &Context<'_>, who: As<'_>, base: &str, body: &Value) -> anyhow::Result<Value> {
    let reply = cx.client.post(who, &format!("{base}/prepare"), body)?.expect(200)?;
    Ok(reply.json()?.clone())
}

fn ran(cx: &Context<'_>, who: As<'_>, base: &str, prepared: &Value) -> anyhow::Result<Reply> {
    let run = json!({"operationId": prepared["operationId"], "preparationId": prepared["preparationId"]});
    cx.client.post_stream(who, &format!("{base}/run"), &run, 20)
}

fn tickets(cx: &Context<'_>) -> anyhow::Result<()> {
    let base = format!("/api/v2/books/{}/intelligence", cx.book);
    let operations = "/api/v2/intelligence/operations";
    cx.pace("display-pairing", 12)?;
    let recap = json!({"mode": "recap", "operationId": seeded(1)});
    let first = prepared(cx, cx.reader(), &base, &recap)?;
    prepared(cx, cx.reader(), &base, &recap)?;
    cx.client
        .get(cx.reader(), &format!("{operations}/{}", seeded(1)))?
        .expect(200)?;
    ran(cx, cx.reader(), &base, &first)?.expect(200)?;
    ran(cx, cx.reader(), &base, &first)?.expect(200)?;
    cx.client
        .get(cx.reader(), &format!("{operations}/{}", seeded(1)))?
        .expect(200)?;
    let run = json!({"operationId": first["operationId"], "preparationId": first["preparationId"]});
    cx.client
        .post(cx.reader(), &format!("{base}/restore"), &run)?
        .expect(200)?;
    let save = json!({"operationId": seeded(1), "block": 0, "format": "note"});
    refused(
        &cx.client.post(cx.reader(), &format!("{base}/save"), &save)?,
        409,
        "intelligence_conflict",
    )?;
    let changed = json!({"mode": "recap", "depth": "quick", "operationId": seeded(1)});
    refused(
        &cx.client.post(cx.reader(), &format!("{base}/prepare"), &changed)?,
        409,
        "intelligence_conflict",
    )?;

    let quiz = prepared(
        cx,
        cx.reader(),
        &base,
        &json!({"mode": "quiz", "count": 2, "restart": true, "operationId": seeded(2)}),
    )?;
    ran(cx, cx.reader(), &base, &quiz)?.expect(200)?;
    let review = json!({"operationId": quiz["operationId"], "preparationId": quiz["preparationId"]});
    refused(
        &cx.client.post(cx.reader(), &format!("{base}/restore"), &review)?,
        409,
        "intelligence_conflict",
    )?;

    let third = prepared(
        cx,
        cx.reader(),
        &base,
        &json!({"mode": "recap", "operationId": seeded(3)}),
    )?;
    let cancel = format!("{operations}/{}/cancel", seeded(3));
    untrusted(cx, Method::POST, &cancel, None)?;
    cx.client
        .send(Method::POST, cx.reader(), &cancel, None, &[])?
        .expect(200)?;
    cx.client
        .get(cx.reader(), &format!("{operations}/{}", seeded(3)))?
        .expect(200)?;
    let late = ran(cx, cx.reader(), &base, &third)?;
    refused(&late, 409, "intelligence_conflict")?;
    refused(
        &cx.client.get(cx.reader(), &format!("{operations}/{MISSING}"))?,
        409,
        "intelligence_conflict",
    )?;
    signed_out(cx, &Method::GET, &format!("{operations}/{}", seeded(1)), None)?;
    on_tv(cx)
}

/// The TV prepares and runs its own requests; the reader's tickets are not its.
fn on_tv(cx: &Context<'_>) -> anyhow::Result<()> {
    pair_tv(cx, cx.reader(), "study-tv", "study-tv-id")?;
    let tv = cx.state.get("study-tv").context("no TV paired")?;
    let base = format!("/api/v2/display/books/{}", cx.book);
    let operations = "/api/v2/display/intelligence/operations";
    cx.pace("display-pairing", 3)?;
    cx.client
        .post_stream(As::Cookie(&tv), &format!("{base}/study"), &json!({"mode": "recap"}), 20)?
        .expect(200)?;
    let mine = prepared(
        cx,
        As::Cookie(&tv),
        &format!("{base}/intelligence"),
        &json!({"mode": "recap", "operationId": seeded(4)}),
    )?;
    ran(cx, As::Cookie(&tv), &format!("{base}/intelligence"), &mine)?.expect(200)?;
    cx.client
        .get(As::Cookie(&tv), &format!("{operations}/{}", seeded(4)))?
        .expect(200)?;
    refused(
        &cx.client.get(As::Cookie(&tv), &format!("{operations}/{}", seeded(1)))?,
        409,
        "intelligence_conflict",
    )?;
    refused(
        &cx.client.get(cx.reader(), &format!("{operations}/{}", seeded(4)))?,
        401,
        "sign_in_required",
    )?;
    let settings = cx
        .client
        .get(As::Cookie(&tv), "/api/v2/display/intelligence")?
        .expect(200)?;
    ensure!(
        settings.json()?["usage"].is_null(),
        "a TV sees no totals: {:?}",
        settings.body
    );
    let id = cx.state.get("study-tv-id").context("no TV paired")?;
    cx.client
        .delete(cx.reader(), &format!("/api/v2/devices/{id}"))?
        .expect(204)?;
    Ok(())
}

fn settings(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = "/api/v2/me/intelligence";
    let shown = cx.client.get(cx.reader(), path)?.expect(200)?;
    let state = shown.json()?.clone();
    cx.client
        .get(cx.reader(), &format!("{path}?book={}", cx.book))?
        .expect(200)?;
    refused(
        &cx.client.get(cx.reader(), &format!("{path}?book={MISSING}"))?,
        404,
        "book_not_found",
    )?;
    refused(
        &cx.client.send(
            Method::GET,
            cx.reader(),
            path,
            None,
            &[("X-WordPerch-Reader", "someone-else")],
        )?,
        403,
        "checkpoint_reader_changed",
    )?;
    let revision = state["revision"].as_i64().context("no revision")?;
    let mut changed = state["settings"].clone();
    changed["defaultModel"] = json!("source");
    changed["tasks"] = json!({"quiz": "auto"});
    let after = cx
        .client
        .send(
            Method::PATCH,
            cx.reader(),
            path,
            Some(&json!({"revision": revision, "settings": changed})),
            &[],
        )?
        .expect(200)?;
    let now = after.json()?["revision"].as_i64().context("no revision")?;
    for (body, status, code) in [
        (
            json!({"revision": revision, "settings": changed}),
            409,
            "intelligence_conflict",
        ),
        (
            json!({"revision": now, "settings": {"defaultModel": "ollama:synthetic"}}),
            422,
            "invalid_preferences",
        ),
        (
            json!({"revision": now, "settings": {"localOnly": false}}),
            422,
            "invalid_preferences",
        ),
        (
            json!({"revision": now, "settings": {"tasks": {"summary": "auto"}}}),
            422,
            "invalid_preferences",
        ),
    ] {
        refused(
            &cx.client.send(Method::PATCH, cx.reader(), path, Some(&body), &[])?,
            status,
            code,
        )?;
    }
    let back = json!({"revision": now, "settings": state["settings"]});
    untrusted(cx, Method::PATCH, path, Some(&back))?;
    cx.client
        .send(Method::PATCH, cx.reader(), path, Some(&back), &[])?
        .expect(200)?;
    signed_out(cx, &Method::GET, path, None)?;
    ensure!(
        text(&state, "localState")? == "unconfigured",
        "no model is set up: {state}"
    );
    Ok(())
}

/// Study with a reader's account (#268, M8 slice 7b), after the accounts' own scenarios: only stand-ins. The owner
/// turns on readers' OpenRouter through OpenCode, the reader's key is checked against `tests/integration/router.py`,
/// and the reader never accepts free models' terms, so every run stops at that refusal before anything is sent.
pub(super) fn accounts() -> Vec<Scenario> {
    vec![Scenario {
        name: "Study with a reader's account stops before a model is asked",
        run: with_account,
    }]
}

/// The reader's settings with `tasks` changed, written over the revision they hold.
fn tasks_set(cx: &Context<'_>, tasks: &Value, default: &str) -> anyhow::Result<Reply> {
    let state = cx.client.get(cx.reader(), SETTINGS)?.expect(200)?;
    let state = state.json()?;
    let mut settings = state["settings"].clone();
    settings["tasks"] = tasks.clone();
    settings["defaultModel"] = json!(default);
    cx.client.send(
        Method::PATCH,
        cx.reader(),
        SETTINGS,
        Some(&json!({"revision": state["revision"], "settings": settings})),
        &[],
    )
}

fn with_account(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = format!("/api/v2/books/{}/study", cx.book);
    let base = format!("/api/v2/books/{}/intelligence", cx.book);
    owner_change(cx, true)?;
    // Signed out, the account is offered but not ready, and asking it stops there.
    cx.client.get(cx.reader(), SETTINGS)?.expect(200)?;
    refused(
        &tasks_set(cx, &json!({"recap": ACCOUNT}), "auto")?,
        422,
        "invalid_preferences",
    )?;
    let signed_out_run = json!({"mode": "recap", "choice": ACCOUNT});
    cx.client
        .post_stream(cx.reader(), &path, &signed_out_run, 20)?
        .expect(200)?;
    let flow = begin(cx)?;
    complete(cx, &flow, &key("5e"))?.expect(200)?;
    let listed = cx.client.get(cx.reader(), SETTINGS)?.expect(200)?;
    ensure!(
        listed.json()?["models"].to_string().contains(ACCOUNT),
        "{:?}",
        listed.body
    );
    // Never the default; chosen for three tasks.
    refused(&tasks_set(cx, &json!({}), ACCOUNT)?, 422, "invalid_preferences")?;
    let chosen = json!({"recap": ACCOUNT, "quiz": ACCOUNT, "explain": ACCOUNT});
    tasks_set(cx, &chosen, "auto")?.expect(200)?;
    for body in [
        json!({"mode": "recap"}),
        json!({"mode": "recap", "choice": ACCOUNT, "depth": "deep"}),
        json!({"mode": "quiz", "count": 3, "restart": true}),
        json!({"mode": "recap", "choice": "source"}),
    ] {
        let reply = cx.client.post_stream(cx.reader(), &path, &body, 20)?.expect(200)?;
        lines(&reply)?;
    }
    refused(
        &cx.client.post(
            cx.reader(),
            &path,
            &json!({"mode": "recap", "choice": "account:claude"}),
        )?,
        409,
        "intelligence_account_required",
    )?;
    // A prepared request names the account and who pays, then stops when it runs.
    let first = prepared(
        cx,
        cx.reader(),
        &base,
        &json!({"mode": "recap", "operationId": seeded(30)}),
    )?;
    ensure!(first["destination"] == "openrouter", "{first}");
    let run = ran(cx, cx.reader(), &base, &first)?.expect(200)?;
    ensure!(last(&run)?["mode"] == "error", "{:?}", run.body);
    // Paced here, at its one request in the bucket: the runs above may take longer than a window's margin.
    cx.pace("display-pairing", 1)?;
    cx.client
        .get(cx.reader(), &format!("/api/v2/intelligence/operations/{}", seeded(30)))?
        .expect(200)?;
    refused(
        &cx.client.post(
            cx.reader(),
            &format!("{base}/restore"),
            &json!({"operationId": seeded(30), "preparationId": first["preparationId"]}),
        )?,
        409,
        "intelligence_conflict",
    )?;
    tasks_set(cx, &json!({}), "auto")?.expect(200)?;
    cx.client.delete(cx.reader(), "/api/v2/me/ai/openrouter")?.expect(200)?;
    owner_change(cx, false).context("turning readers' accounts off")
}
