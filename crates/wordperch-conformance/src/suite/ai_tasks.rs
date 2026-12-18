//! The reader's AI tasks and saved conversations (#268, M8 slice 7a): the task list, one task, its stream and Stop;
//! conversations listed, made, read, changed, stopped and deleted; the chat's model menu and its favourites; each for
//! the reader and their paired TV. Rust answers them only with `WORDPERCH_RUST_INTELLIGENCE=on`.
//!
//! `tests/integration/serve.py` seeds finished work only (`ai_rows`, `ai_task_rows`), so no server runs a model and
//! the start-up sweep changes nothing. No account of the reader's is set up: every conversation's model resolves to
//! none, and the menu lists no account.

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::json;

use super::annotations::{pair_tv, signed_out, untrusted};
use super::{Context, Scenario, refused, text};
use crate::client::{As, NO_ORIGIN, Payload};

const MISSING: &str = "00000000-0000-4000-8000-000000000000";
const NDJSON: (&str, &str) = ("Accept", "application/x-ndjson");

fn ai(n: u8) -> String {
    format!("5eed7000-0000-4000-8000-0000000000{n:02}")
}

fn seeded(n: u8) -> String {
    format!("5eedb000-0000-4000-8000-0000000000{n:02}")
}

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "AI tasks are listed, read, followed and stopped",
            run: tasks,
        },
        Scenario {
            name: "conversations are listed and read",
            run: threads,
        },
        Scenario {
            name: "a conversation is made, changed, stopped and deleted",
            run: thread_changes,
        },
        Scenario {
            name: "the chat's model menu and its favourites",
            run: models,
        },
        Scenario {
            name: "a paired TV sees its reader's AI tasks and conversations",
            run: on_tv,
        },
    ]
}

fn tasks(cx: &Context<'_>) -> anyhow::Result<()> {
    let base = "/api/v2/me/ai/tasks";
    let list = cx.client.get(cx.reader(), base)?.expect(200)?;
    ensure!(
        list.json()?["recent"].as_array().is_some_and(|r| r.len() >= 5),
        "the week's tasks are listed: {:?}",
        list.body
    );
    for id in [ai(21), ai(22), seeded(1), seeded(2), seeded(3), seeded(4)] {
        cx.client.get(cx.reader(), &format!("{base}/{id}"))?.expect(200)?;
    }
    for id in [ai(23), MISSING.to_owned(), "x".repeat(65)] {
        refused(
            &cx.client.get(cx.reader(), &format!("{base}/{id}"))?,
            404,
            "ai_task_not_found",
        )?;
    }
    for path in [base.to_owned(), format!("{base}/events"), format!("{base}/{}", ai(21))] {
        signed_out(cx, &Method::GET, &path, None)?;
        // A request that takes only NDJSON gets no JSON, refusal or reply.
        cx.client
            .send(Method::GET, As::Nobody, &path, None, &[NDJSON])?
            .expect(406)?;
    }
    cx.client
        .send(Method::GET, cx.reader(), base, None, &[NDJSON])?
        .expect(406)?;
    let stream = cx
        .client
        .stream(cx.reader(), &format!("{base}/events"), 1, 10, |line| {
            line["type"] == "snapshot"
        })?
        .expect(200)?;
    ensure!(
        stream.json()?["lines"][0]["type"] == "snapshot",
        "the stream opens with a snapshot: {:?}",
        stream.body
    );
    // Stop on a task that already ended changes nothing; another's background task isn't the reader's.
    let stop = |id: &str| format!("{base}/{id}/cancel");
    cx.client.post(cx.reader(), &stop(&ai(21)), &json!({}))?.expect(200)?;
    cx.client
        .post(cx.reader(), &stop(&seeded(2)), &json!({}))?
        .expect(200)?;
    refused(
        &cx.client.post(cx.reader(), &stop(&ai(23)), &json!({}))?,
        404,
        "ai_task_not_found",
    )?;
    refused(
        &cx.client.post(cx.reader(), &stop(&"x".repeat(65)), &json!({}))?,
        404,
        "ai_task_not_found",
    )?;
    untrusted(cx, Method::POST, &stop(&ai(21)), Some(&json!({})))?;
    signed_out(cx, &Method::POST, &stop(&ai(21)), Some(&json!({})))?;
    cx.client
        .send(
            Method::POST,
            cx.reader(),
            &stop(&ai(21)),
            Some(&json!({})),
            &[NO_ORIGIN, NDJSON],
        )?
        .expect(406)?;
    Ok(())
}

fn threads(cx: &Context<'_>) -> anyhow::Result<()> {
    let base = "/api/v2/me/ai/threads";
    let book = cx.book;
    for query in [
        String::new(),
        "?archived=true".to_owned(),
        "?archived=TRUE".to_owned(),
        "?mode=explain".to_owned(),
        "?mode=xray".to_owned(),
        format!("?book={book}"),
        "?q=key".to_owned(),
        "?q=%20Keel%20".to_owned(),
        "?q=nothing+here".to_owned(),
    ] {
        cx.client.get(cx.reader(), &format!("{base}{query}"))?.expect(200)?;
    }
    for id in [ai(1), ai(2), seeded(11), seeded(12), seeded(13)] {
        cx.client.get(cx.reader(), &format!("{base}/{id}"))?.expect(200)?;
    }
    for id in [MISSING.to_owned(), "x".repeat(65)] {
        refused(
            &cx.client.get(cx.reader(), &format!("{base}/{id}"))?,
            404,
            "ai_thread_not_found",
        )?;
    }
    signed_out(cx, &Method::GET, base, None)?;
    signed_out(cx, &Method::GET, &format!("{base}/{}", ai(1)), None)?;
    cx.client
        .send(Method::GET, cx.reader(), base, None, &[NDJSON])?
        .expect(406)?;
    Ok(())
}

fn thread_changes(cx: &Context<'_>) -> anyhow::Result<()> {
    let base = "/api/v2/me/ai/threads";
    let made = cx
        .client
        .post(cx.reader(), base, &json!({"mode": "ask"}))?
        .expect(200)?;
    let id = text(made.json()?, "id")?;
    let about = cx
        .client
        .post(
            cx.reader(),
            base,
            &json!({"mode": "explain", "book": cx.book, "title": "  The bell\nrings "}),
        )?
        .expect(200)?;
    ensure!(
        about.json()?["bookTitle"].is_string(),
        "a conversation about a book names it: {:?}",
        about.body
    );
    for bad in [
        json!({"mode": "chat"}),
        json!({"mode": "ask", "choice": {"account": "ollama"}}),
    ] {
        refused(&cx.client.post(cx.reader(), base, &bad)?, 422, "invalid_ai_thread")?;
    }
    refused(
        &cx.client
            .post(cx.reader(), base, &json!({"mode": "ask", "book": MISSING}))?,
        404,
        "book_not_found",
    )?;
    cx.client
        .post_raw(cx.reader(), base, "text/plain", b"{\"mode\":\"ask\"}")?
        .expect(415)?;
    untrusted(cx, Method::POST, base, Some(&json!({"mode": "ask"})))?;
    signed_out(cx, &Method::POST, base, Some(&json!({"mode": "ask"})))?;

    let one = format!("{base}/{id}");
    for change in [
        json!({"title": "Renamed", "pinned": true}),
        json!({"archived": true}),
        json!({"choice": {"account": "account:openrouter", "model": "synthetic/a:free"}}),
        json!({"archived": false, "pinned": false}),
    ] {
        cx.client
            .send(Method::PATCH, cx.reader(), &one, Some(&change), &[])?
            .expect(200)?;
    }
    refused(
        &cx.client.send(
            Method::PATCH,
            cx.reader(),
            &format!("{base}/{MISSING}"),
            Some(&json!({"pinned": true})),
            &[],
        )?,
        404,
        "ai_thread_not_found",
    )?;
    untrusted(cx, Method::PATCH, &one, Some(&json!({"pinned": true})))?;
    cx.client
        .post(cx.reader(), &format!("{one}/stop"), &json!({}))?
        .expect(200)?;
    refused(
        &cx.client
            .post(cx.reader(), &format!("{base}/{MISSING}/stop"), &json!({}))?,
        404,
        "ai_thread_not_found",
    )?;
    untrusted(cx, Method::DELETE, &one, None)?;
    cx.client.delete(cx.reader(), &one)?.expect(204)?;
    refused(&cx.client.get(cx.reader(), &one)?, 404, "ai_thread_not_found")?;
    refused(&cx.client.delete(cx.reader(), &one)?, 404, "ai_thread_not_found")?;
    let other = text(about.json()?, "id")?;
    cx.client.delete(cx.reader(), &format!("{base}/{other}"))?.expect(204)?;
    Ok(())
}

fn models(cx: &Context<'_>) -> anyhow::Result<()> {
    let menu = "/api/v2/me/ai/models";
    let favorites = "/api/v2/me/ai/models/favorites";
    cx.client.get(cx.reader(), menu)?.expect(200)?;
    let starred = json!({"favorites": [{"account": "account:openrouter", "model": "synthetic/a:free"},
                                       {"account": "account:claude"}]});
    let echoed = cx.client.put(cx.reader(), favorites, &starred)?.expect(200)?;
    ensure!(
        echoed.json()?["favorites"].as_array().is_some_and(|f| f.len() == 2),
        "the favourites are echoed: {:?}",
        echoed.body
    );
    cx.client.get(cx.reader(), menu)?.expect(200)?;
    // Checked in Kotlin's order: too many or twice, then each in turn, an account not offered refused as a
    // conversation's choice would be.
    for (bad, code) in [
        (
            json!({"favorites": [{"account": "account:claude"}, {"account": "account:claude"}]}),
            "invalid_preferences",
        ),
        (
            json!({"favorites": [{"account": " "}, {"account": "ollama"}]}),
            "invalid_preferences",
        ),
        (
            json!({"favorites": [{"account": "ollama"}, {"account": " "}]}),
            "invalid_ai_thread",
        ),
    ] {
        refused(&cx.client.put(cx.reader(), favorites, &bad)?, 422, code)?;
    }
    cx.client
        .send_payload(
            Method::PUT,
            cx.reader(),
            favorites,
            Payload::Raw("text/plain", b"{}"),
            &[],
        )?
        .expect(415)?;
    cx.client
        .put(cx.reader(), favorites, &json!({"favorites": []}))?
        .expect(200)?;
    cx.client.put(cx.reader(), favorites, &json!({}))?.expect(200)?;
    untrusted(cx, Method::PUT, favorites, Some(&starred))?;
    signed_out(cx, &Method::PUT, favorites, Some(&starred))?;
    signed_out(cx, &Method::GET, menu, None)?;
    cx.client
        .send(Method::GET, cx.reader(), menu, None, &[NDJSON])?
        .expect(406)?;
    Ok(())
}

fn on_tv(cx: &Context<'_>) -> anyhow::Result<()> {
    pair_tv(cx, cx.reader(), "ai-tv", "ai-tv-id")?;
    let tv = cx.state.get("ai-tv").context("no TV paired")?;
    let base = "/api/v2/display/me/ai";
    for path in [
        format!("{base}/tasks"),
        format!("{base}/tasks/{}", ai(21)),
        format!("{base}/threads"),
        format!("{base}/threads/{}", ai(1)),
        format!("{base}/models"),
    ] {
        cx.client.get(As::Cookie(&tv), &path)?.expect(200)?;
        signed_out(cx, &Method::GET, &path, None)?;
        // A reader's cookie is not a TV's.
        refused(&cx.client.get(cx.reader(), &path)?, 401, "sign_in_required")?;
    }
    cx.client
        .stream(As::Cookie(&tv), &format!("{base}/tasks/events"), 1, 10, |line| {
            line["type"] == "snapshot"
        })?
        .expect(200)?;
    let made = cx
        .client
        .post(
            As::Cookie(&tv),
            &format!("{base}/threads"),
            &json!({"mode": "recap", "book": cx.book}),
        )?
        .expect(200)?;
    let id = text(made.json()?, "id")?;
    cx.client
        .delete(As::Cookie(&tv), &format!("{base}/threads/{id}"))?
        .expect(204)?;
    cx.client
        .put(
            As::Cookie(&tv),
            &format!("{base}/models/favorites"),
            &json!({"favorites": []}),
        )?
        .expect(200)?;
    let device = cx.state.get("ai-tv-id").context("no TV paired")?;
    cx.client
        .delete(cx.reader(), &format!("/api/v2/devices/{device}"))?
        .expect(204)?;
    refused(
        &cx.client.get(As::Cookie(&tv), &format!("{base}/tasks"))?,
        401,
        "sign_in_required",
    )
}
