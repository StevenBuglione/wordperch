//! Ask, Word and X-Ray's person view, and a conversation's answers (#268, M8 slice 7b), for the reader and their
//! paired TV. Rust answers them only with `WORDPERCH_RUST_INTELLIGENCE=on`.
//!
//! No model is set up and no reader has an AI account (these run before `ai_accounts` turns readers' OpenCode on),
//! so every answer is the book's own: the passages, the built views, and refusals for a model or account asked
//! for. The reader has read the book's one chapter, where Mara and Jory are named.

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::annotations::{pair_tv, signed_out, untrusted};
use super::{Context, Scenario, refused, text};
use crate::client::As;

const MISSING: &str = "00000000-0000-4000-8000-000000000000";
const THREADS: &str = "/api/v2/me/ai/threads";
const ACCOUNT: &str = "account:openrouter";

fn operation(n: u8) -> String {
    format!("5eedd000-0000-4000-8000-0000000000{n:02}")
}

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "Ask answers from what was read",
            run: ask,
        },
        Scenario {
            name: "Word looks up a word in what was read",
            run: word,
        },
        Scenario {
            name: "X-Ray's person view counts what was read",
            run: person,
        },
        Scenario {
            name: "a paired TV asks and reads X-Ray's people",
            run: on_tv,
        },
        Scenario {
            name: "a conversation's message is answered from the book",
            run: messages,
        },
        Scenario {
            name: "the owner's background AI tasks",
            run: background,
        },
    ]
}

fn ask(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = format!("/api/v2/books/{}/ask", cx.book);
    for body in [
        json!({"question": "Who is Mara?"}),
        json!({"question": "  Who is Jory?  ", "previous": "Who is Mara?"}),
        json!({"question": "Show me a table of the characters"}),
        json!({"question": "Make a glossary of names, only people"}),
        json!({"question": "What are my notes?"}),
        json!({"question": "Quiz me on what I've read"}),
        json!({"question": "Who is with Mara in chapter 1?"}),
        json!({"question": "What happens in chapter 9?"}),
        json!({"question": "Who is Mara?", "choice": "auto"}),
        json!({"question": "Who is Mara?", "choice": "source", "operationId": operation(1)}),
        json!({"question": "Who is Mara?", "noteId": "no-such-note"}),
    ] {
        cx.client.post(cx.reader(), &path, &body)?.expect(200)?;
    }
    for (body, status, code) in [
        (json!({"question": "a"}), 422, "invalid_question"),
        (json!({"question": "Who\u{7} is Mara?"}), 422, "invalid_question"),
        (
            json!({"question": "Who is Mara?", "previous": "x".repeat(301)}),
            422,
            "invalid_question",
        ),
        (
            json!({"question": "Who is Mara?", "noteId": ""}),
            422,
            "invalid_question",
        ),
        (
            json!({"question": "Who is Mara?", "choice": ACCOUNT}),
            409,
            "intelligence_account_required",
        ),
        (
            json!({"question": "Who is Mara?", "choice": "ollama"}),
            403,
            "provider_grant_required",
        ),
    ] {
        refused(&cx.client.post(cx.reader(), &path, &body)?, status, code)?;
    }
    // A built view needs no model, so the model asked for is never resolved.
    cx.client
        .post(
            cx.reader(),
            &path,
            &json!({"question": "Show me a table of the characters", "choice": ACCOUNT}),
        )?
        .expect(200)?;
    explain(cx, &path)?;
    refused(
        &cx.client.post(
            cx.reader(),
            &format!("/api/v2/books/{MISSING}/ask"),
            &json!({"question": "Who is Mara?"}),
        )?,
        404,
        "book_not_found",
    )?;
    let question = json!({"question": "Who is Mara?"});
    untrusted(cx, Method::POST, &path, Some(&question))?;
    signed_out(cx, &Method::POST, &path, Some(&question))?;
    cx.client
        .post_raw(cx.reader(), &path, "text/plain", b"{\"question\":\"Who is Mara?\"}")?
        .expect(415)?;
    Ok(())
}

/// A highlight explained, from the passage it is in.
fn explain(cx: &Context<'_>, path: &str) -> anyhow::Result<()> {
    let (_, href) = cx.chapter()?;
    let id = "00000000-0000-4000-8000-00000000d7b1";
    cx.client
        .post(
            cx.reader(),
            &format!("/api/v2/books/{}/notes", cx.book),
            &json!({"id": id, "href": href, "start": 0, "end": 24, "quote": "Mara", "body": "Who is she?"}),
        )?
        .expect(201)?;
    for question in ["What does this mean?", "Why does it matter here?"] {
        cx.client
            .post(cx.reader(), path, &json!({"question": question, "noteId": id}))?
            .expect(200)?;
    }
    cx.client
        .delete(cx.reader(), &format!("/api/v2/notes/{id}"))?
        .expect(204)?;
    Ok(())
}

fn word(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = format!("/api/v2/books/{}/word", cx.book);
    let (edition, href) = cx.chapter()?;
    for body in [
        json!({"word": "Mara"}),
        json!({"word": " mara, ", "translateTo": "es"}),
        json!({"word": "Jory", "define": false}),
        json!({"word": "lantern", "sentence": "A lantern swung."}),
        json!({"word": "Mara", "operationId": operation(2),
               "location": {"edition": edition, "href": href, "start": 0, "end": 4}}),
        json!({"word": "Mara", "choice": "auto"}),
    ] {
        cx.client.post(cx.reader(), &path, &body)?.expect(200)?;
    }
    for (body, status, code) in [
        (json!({"word": "x".repeat(81)}), 422, "invalid_word"),
        (json!({"word": "!!"}), 422, "invalid_word"),
        (json!({"word": "Mara", "translateTo": "xx"}), 422, "invalid_word"),
        (
            json!({"word": "Mara", "operationId": "not-an-operation"}),
            422,
            "invalid_word",
        ),
        (
            json!({"word": "Mara", "location": {"edition": edition, "href": href, "start": 0, "end": 4}}),
            422,
            "invalid_word",
        ),
        (
            json!({"word": "Mara", "choice": ACCOUNT}),
            409,
            "intelligence_account_required",
        ),
    ] {
        refused(&cx.client.post(cx.reader(), &path, &body)?, status, code)?;
    }
    refused(
        &cx.client.post(
            cx.reader(),
            &format!("/api/v2/books/{MISSING}/word"),
            &json!({"word": "Mara"}),
        )?,
        404,
        "book_not_found",
    )?;
    let body = json!({"word": "Mara"});
    untrusted(cx, Method::POST, &path, Some(&body))?;
    signed_out(cx, &Method::POST, &path, Some(&body))?;
    Ok(())
}

fn person(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = format!("/api/v2/books/{}/xray/person", cx.book);
    let mara = cx.client.get(cx.reader(), &format!("{path}?name=Mara"))?.expect(200)?;
    ensure!(
        mara.json()?["total"].as_i64().is_some_and(|t| t > 0),
        "Mara is counted: {:?}",
        mara.body
    );
    for name in ["%20Jory%20", "Nobody%20Here"] {
        cx.client
            .get(cx.reader(), &format!("{path}?name={name}"))?
            .expect(200)?;
    }
    for query in ["?name=M", "", "?name=%07Mara"] {
        refused(
            &cx.client.get(cx.reader(), &format!("{path}{query}"))?,
            422,
            "invalid_xray",
        )?;
    }
    // Describing someone takes up an offer only a model makes.
    let offer = json!({"name": "Mara", "offer": {"model": "synthetic/a", "proof": "p"}, "operationId": operation(3)});
    refused(
        &cx.client.post(cx.reader(), &path, &offer)?,
        409,
        "intelligence_conflict",
    )?;
    let mut stale = offer.clone();
    stale["operationId"] = json!("not-an-operation");
    refused(&cx.client.post(cx.reader(), &path, &stale)?, 422, "invalid_xray")?;
    refused(
        &cx.client
            .get(cx.reader(), &format!("/api/v2/books/{MISSING}/xray/person?name=Mara"))?,
        404,
        "book_not_found",
    )?;
    signed_out(cx, &Method::GET, &format!("{path}?name=Mara"), None)?;
    untrusted(cx, Method::POST, &path, Some(&offer))?;
    Ok(())
}

fn on_tv(cx: &Context<'_>) -> anyhow::Result<()> {
    pair_tv(cx, cx.reader(), "ask-tv", "ask-tv-id")?;
    let tv = cx.state.get("ask-tv").context("no TV paired")?;
    let base = format!("/api/v2/display/books/{}", cx.book);
    cx.client
        .post(
            As::Cookie(&tv),
            &format!("{base}/ask"),
            &json!({"question": "Who is Mara?"}),
        )?
        .expect(200)?;
    cx.client
        .get(As::Cookie(&tv), &format!("{base}/xray/person?name=Mara"))?
        .expect(200)?;
    let offer = json!({"name": "Mara", "offer": {"model": "synthetic/a", "proof": "p"}, "operationId": operation(4)});
    refused(
        &cx.client
            .post(As::Cookie(&tv), &format!("{base}/xray/person"), &offer)?,
        409,
        "intelligence_conflict",
    )?;
    // A reader's cookie is not a TV's.
    refused(
        &cx.client.post(
            cx.reader(),
            &format!("{base}/ask"),
            &json!({"question": "Who is Mara?"}),
        )?,
        401,
        "sign_in_required",
    )?;
    signed_out(cx, &Method::GET, &format!("{base}/xray/person?name=Mara"), None)?;
    let id = cx.state.get("ask-tv-id").context("no TV paired")?;
    cx.client
        .delete(cx.reader(), &format!("/api/v2/devices/{id}"))?
        .expect(204)?;
    Ok(())
}

/// Waits, unrecorded, until conversation `id` holds `count` messages and its task has ended: its answers are written
/// in the background, and the task ends a moment after its answer is saved.
pub(super) fn answered(cx: &Context<'_>, who: As<'_>, id: &str, count: usize) -> anyhow::Result<()> {
    let quiet = cx.client.unrecorded()?;
    for _ in 0..200 {
        let page = quiet.get(who, &format!("{THREADS}/{id}"))?.expect(200)?;
        let page = page.json()?;
        if page["messages"].as_array().is_some_and(|m| m.len() >= count) && page["thread"]["liveTask"].is_null() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    anyhow::bail!("conversation {id} was never answered")
}

fn send(cx: &Context<'_>, who: As<'_>, id: &str, body: &Value) -> anyhow::Result<()> {
    cx.client
        .post(who, &format!("{THREADS}/{id}/messages"), body)?
        .expect(200)?;
    Ok(())
}

fn messages(cx: &Context<'_>) -> anyhow::Result<()> {
    let made = |mode: &str| -> anyhow::Result<String> {
        let thread = cx
            .client
            .post(cx.reader(), THREADS, &json!({"mode": mode, "book": cx.book}))?
            .expect(200)?;
        text(thread.json()?, "id")
    };
    let ask = made("ask")?;
    let one = format!("{THREADS}/{ask}/messages");
    // With no account of the reader's, a message names none and isn't answered.
    refused(
        &cx.client.post(
            cx.reader(),
            &one,
            &json!({"text": "Who is Mara?", "operationId": operation(10)}),
        )?,
        422,
        "ai_model_required",
    )?;
    let choice = json!({"account": ACCOUNT});
    let table = json!({"text": "Show me a table of the characters", "operationId": operation(11), "choice": choice});
    send(cx, cx.reader(), &ask, &table)?;
    answered(cx, cx.reader(), &ask, 2)?;
    // The same send again is the same message.
    send(cx, cx.reader(), &ask, &table)?;
    send(
        cx,
        cx.reader(),
        &ask,
        &json!({"text": "Who is Mara?", "operationId": operation(12), "choice": choice}),
    )?;
    answered(cx, cx.reader(), &ask, 4)?;
    cx.client.get(cx.reader(), &format!("{THREADS}/{ask}"))?.expect(200)?;

    let explain = made("explain")?;
    let context = json!([{"kind": "passage", "label": "Chapter 1", "quote": "  Mara  "}]);
    send(
        cx,
        cx.reader(),
        &explain,
        &json!({"text": "Make me a glossary", "operationId": operation(13), "choice": choice, "context": context}),
    )?;
    answered(cx, cx.reader(), &explain, 2)?;
    cx.client
        .get(cx.reader(), &format!("{THREADS}/{explain}"))?
        .expect(200)?;

    let words = made("words")?;
    send(
        cx,
        cx.reader(),
        &words,
        &json!({"text": "Mara", "operationId": operation(14), "choice": choice}),
    )?;
    answered(cx, cx.reader(), &words, 2)?;
    pair_tv(cx, cx.reader(), "ask-tv-chat", "ask-tv-chat-id")?;
    let tv = cx.state.get("ask-tv-chat").context("no TV paired")?;
    // A TV has no Words: its message is saved and answered with the refusal.
    let display = format!("/api/v2/display/me/ai/threads/{words}/messages");
    cx.client
        .post(
            As::Cookie(&tv),
            &display,
            &json!({"text": "Jory", "operationId": operation(15), "choice": choice}),
        )?
        .expect(200)?;
    answered(cx, cx.reader(), &words, 4)?;
    cx.client.get(cx.reader(), &format!("{THREADS}/{words}"))?.expect(200)?;

    untrusted(cx, Method::POST, &one, Some(&table))?;
    signed_out(cx, &Method::POST, &one, Some(&table))?;
    refused(
        &cx.client
            .post(cx.reader(), &format!("{THREADS}/{MISSING}/messages"), &table)?,
        404,
        "ai_thread_not_found",
    )?;
    let id = cx.state.get("ask-tv-chat-id").context("no TV paired")?;
    cx.client
        .delete(cx.reader(), &format!("/api/v2/devices/{id}"))?
        .expect(204)?;
    for thread in [ask, explain, words] {
        cx.client
            .delete(cx.reader(), &format!("{THREADS}/{thread}"))?
            .expect(204)?;
    }
    Ok(())
}

fn background(cx: &Context<'_>) -> anyhow::Result<()> {
    let base = "/api/v2/admin/ai/tasks";
    let owner = cx.owner_cookie();
    cx.client.get(As::Cookie(&owner), base)?.expect(200)?;
    for id in [MISSING.to_owned(), "x".repeat(65)] {
        refused(
            &cx.client
                .post(As::Cookie(&owner), &format!("{base}/{id}/cancel"), &json!({}))?,
            404,
            "ai_task_not_found",
        )?;
    }
    // A reader is no owner.
    cx.client.get(cx.reader(), base)?;
    cx.client.get(As::Nobody, base)?;
    cx.client
        .post(cx.reader(), &format!("{base}/{MISSING}/cancel"), &json!({}))?;
    Ok(())
}
