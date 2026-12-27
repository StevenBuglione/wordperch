use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::ai_accounts::{begin, complete, key, owner_change};
use super::{Context, Scenario, refused, text};
use crate::json::Lookup as _;

const ACCOUNT: &str = "account:openrouter";
const SETTINGS: &str = "/api/v2/me/intelligence";
const THREADS: &str = "/api/v2/me/ai/threads";

fn unreachable(response: &super::Reply) -> anyhow::Result<()> {
    refused(response, 503, "openrouter_unavailable")
}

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

fn set_tasks(cx: &Context<'_>, tasks: &Value) -> anyhow::Result<()> {
    let state = cx.client.get(cx.reader(), SETTINGS)?.expect(200)?;
    let state = state.json()?;
    let mut settings = state.at("settings").clone();
    settings.put("tasks", tasks.clone())?;
    cx.client
        .send(
            Method::PATCH,
            cx.reader(),
            SETTINGS,
            Some(&json!({"revision": state.at("revision"), "settings": settings})),
            &[],
        )?
        .expect(200)?;
    Ok(())
}

pub(super) fn accept_free_terms(cx: &Context<'_>) -> anyhow::Result<()> {
    let state = cx.client.get(cx.reader(), SETTINGS)?.expect(200)?;
    let state = state.json()?;
    let mut settings = state.at("settings").clone();
    settings.put("openRouterFreeAcceptedAt", json!(1))?;
    let change = json!({"revision": state.at("revision"), "settings": settings});
    cx.client
        .send(Method::PATCH, cx.reader(), SETTINGS, Some(&change), &[])?
        .expect(200)?;
    Ok(())
}

fn connect(cx: &Context<'_>) -> anyhow::Result<()> {
    owner_change(cx, true)?;
    accept_free_terms(cx)?;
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
    accept_free_terms(cx)?;
    cx.client.get(cx.reader(), "/api/v2/me/ai/models")?.expect(200)?;
    let ask = format!("/api/v2/books/{}/ask", cx.book);
    for automatic in [
        json!({"question": "Who is Mara?"}),
        json!({"question": "Who is Mara?", "choice": "auto"}),
    ] {
        cx.client
            .post(cx.reader(), &ask, &automatic)?
            .expect(200)
            .context("Automatic without an account")?;
    }
    let question = json!({"question": "Who is Mara?", "choice": ACCOUNT, "operationId": operation(1)});
    refused(
        &cx.client.post(cx.reader(), &ask, &question)?,
        409,
        "intelligence_account_required",
    )
    .context("before an account")?;
    connect(cx)?;
    let menu = cx.client.get(cx.reader(), "/api/v2/me/ai/models")?.expect(200)?;
    ensure!(menu.json()?.to_string().contains(ACCOUNT), "{:?}", menu.body);
    for (n, body) in [
        (2, json!({"question": "Who is Mara?", "choice": ACCOUNT})),
        (
            3,
            json!({"question": "Who is with Mara in chapter 1?", "choice": ACCOUNT}),
        ),
    ] {
        let mut body = body;
        body.put("operationId", json!(operation(n)))?;
        unreachable(&cx.client.post(cx.reader(), &ask, &body)?).with_context(|| format!("question {n}"))?;
    }
    cx.client.post(
        cx.reader(),
        &ask,
        &json!({"question": "Who is Mara?", "choice": ACCOUNT, "model": "not a model"}),
    )?;
    let paid =
        json!({"question": "Who is Mara?", "choice": ACCOUNT, "model": "synthetic/other", "operationId": operation(4)});
    refused(&cx.client.post(cx.reader(), &ask, &paid)?, 409, "intelligence_conflict").context("a paid model")?;
    explain(cx, &ask)?;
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
        .expect(200)
        .context("a word")?;
    conversation(cx)?;
    disconnect(cx)
}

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
        .expect(200)
        .context("a passage")?;
    cx.client
        .delete(cx.reader(), &format!("/api/v2/notes/{id}"))?
        .expect(204)?;
    Ok(())
}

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
    super::ask::answered(cx, cx.reader(), &id, 2)?;
    cx.client.get(cx.reader(), &format!("{THREADS}/{id}"))?.expect(200)?;
    cx.client.delete(cx.reader(), &format!("{THREADS}/{id}"))?.expect(204)?;
    without_a_book(cx)
}

fn without_a_book(cx: &Context<'_>) -> anyhow::Result<()> {
    let thread = cx
        .client
        .post(cx.reader(), THREADS, &json!({"mode": "ask"}))?
        .expect(200)?;
    let id = text(thread.json()?, "id")?;
    let sent = cx
        .client
        .post(
            cx.reader(),
            &format!("{THREADS}/{id}/messages"),
            &json!({"text": "What should I read next?\nSomething short.", "operationId": operation(13)}),
        )?
        .expect(200)?;
    ensure!(
        sent.json()?.at("thread").to_string().contains(ACCOUNT),
        "the connected account answers by default: {:?}",
        sent.body
    );
    super::ask::answered(cx, cx.reader(), &id, 2)?;
    let page = cx.client.get(cx.reader(), &format!("{THREADS}/{id}"))?.expect(200)?;
    ensure!(
        !page.json()?.to_string().contains("book_not_found"),
        "a chat needs no book: {:?}",
        page.body
    );
    cx.client.delete(cx.reader(), &format!("{THREADS}/{id}"))?.expect(204)?;
    Ok(())
}

fn offered(cx: &Context<'_>) -> anyhow::Result<()> {
    connect(cx)?;
    set_tasks(cx, &json!({"xray": ACCOUNT}))?;
    let path = format!("/api/v2/books/{}/xray/person", cx.book);
    let mara = cx.client.get(cx.reader(), &format!("{path}?name=Mara"))?.expect(200)?;
    let offer = mara.json()?.at("offer").clone();
    ensure!(offer.at("model").is_string(), "an offer is made: {:?}", mara.body);
    cx.client
        .get(cx.reader(), &format!("{path}?name=Nobody%20Here"))?
        .expect(200)?;
    let mut forged = offer.clone();
    forged.put("model", json!("synthetic/other"))?;
    for (n, name, offer) in [(7, "Mara", &forged), (8, "Jory", &offer)] {
        let body = json!({"name": name, "offer": offer, "operationId": operation(n)});
        refused(
            &cx.client.post(cx.reader(), &path, &body)?,
            409,
            "intelligence_conflict",
        )?;
    }
    let body = json!({"name": "Mara", "offer": offer, "operationId": operation(9)});
    unreachable(&cx.client.post(cx.reader(), &path, &body)?).context("a person")?;
    set_tasks(cx, &json!({}))?;
    disconnect(cx).context("signing out")
}
