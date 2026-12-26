use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::{Context, Scenario, refused, text};
use crate::client::As;
use crate::json::Lookup as _;

const HOME: &str = "/api/v2/me/notebook";
const PAGES: &str = "/api/v2/me/notebook/pages";
const TIDE: &str = "conformance-tide";
const KAY: &str = "conformance-kay";
const ELSEWHERE: (&str, &str) = ("Origin", "https://elsewhere.example");

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a notebook refuses strangers and what it cannot keep",
            run: refusals,
        },
        Scenario {
            name: "notebook pages are written, found, undone and deleted",
            run: written,
        },
    ]
}

fn changes(page: &str) -> String {
    format!("{PAGES}/{page}/changes")
}

fn rewrite(operation: &str, revision: i64, block: &str, words: &str) -> Value {
    json!({"operationId": operation, "revision": revision,
        "operations": [{"type": "change", "block": block, "text": words}]})
}

fn undo(cx: &Context<'_>, change: &str) -> anyhow::Result<Value> {
    let path = format!("{HOME}/changes/{change}/undo");
    let undone = cx
        .client
        .send(Method::POST, cx.reader(), &path, None, &[])?
        .expect(200)?;
    Ok(undone.json()?.clone())
}

fn refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    let c = cx.client;
    let page = json!({"operationId": "conformance-none", "title": "None"});
    for path in [HOME, PAGES, &format!("{PAGES}/{TIDE}"), &changes(TIDE)] {
        refused(&c.get(As::Nobody, path)?, 401, "sign_in_required")?;
    }
    refused(&c.post(As::Nobody, PAGES, &page)?, 401, "sign_in_required")?;
    let other_site = c.send(Method::POST, cx.reader(), PAGES, Some(&page), &[ELSEWHERE])?;
    refused(&other_site, 403, "untrusted_origin")?;
    for path in [
        format!("{PAGES}/missing"),
        changes("missing"),
        format!("{PAGES}/missing/markdown"),
    ] {
        refused(&c.get(cx.reader(), &path)?, 404, "notebook_page_not_found")?;
    }
    refused(
        &c.delete(cx.reader(), &format!("{PAGES}/missing"))?,
        404,
        "notebook_page_not_found",
    )?;
    let missing = format!("{HOME}/changes/missing/undo");
    let missing = c.send(Method::POST, cx.reader(), &missing, None, &[])?;
    refused(&missing, 404, "notebook_change_not_found")?;
    for (wrong, status, code) in [
        (json!({"title": "No operation"}), 400, "invalid_notebook"),
        (json!({"operationId": "short", "title": "One"}), 422, "invalid_notebook"),
        (
            json!({"operationId": "conformance-none", "title": "One", "blocks": [{"kind": "picture"}]}),
            422,
            "invalid_notebook_block",
        ),
        (
            json!({"operationId": "conformance-none", "title": "One", "book": "nowhere"}),
            404,
            "book_not_found",
        ),
    ] {
        refused(&c.post(cx.reader(), PAGES, &wrong)?, status, code)?;
    }
    Ok(())
}

fn written(cx: &Context<'_>) -> anyhow::Result<()> {
    let c = cx.client;
    let kay = json!({"operationId": "conformance-make-kay", "id": KAY, "title": "Kay", "kind": "person",
        "blocks": [{"id": "b1", "kind": "paragraph", "text": "Keeps the tide."}]});
    c.post(cx.reader(), PAGES, &kay)?.expect(201)?;
    let tide = json!({"operationId": "conformance-make-tide", "id": TIDE, "title": "What the tide keeps",
        "kind": "idea", "book": cx.book, "blocks": [
            {"id": "b1", "kind": "heading", "text": "Keeping", "fields": {"level": 2}},
            {"id": "b2", "kind": "passage", "text": "The iron key.", "sources": [
                {"kind": "passage", "book": cx.book, "chapter": 1}]},
            {"id": "b3", "kind": "link", "fields": {"id": KAY}},
            {"id": "b4", "kind": "mosaic", "text": "A kind no app knows.", "fields": {"tiles": 3}},
            {"id": "b5", "kind": "prompt", "text": "Who kept the key?"}]});
    c.post(cx.reader(), PAGES, &tide)?.expect(201)?;
    let edited = c
        .post(
            cx.reader(),
            &changes(TIDE),
            &rewrite("conformance-edit-one", 1, "b4", "Still shown."),
        )?
        .expect(200)?;
    let change = text(edited.json()?.at("change"), "id")?;
    let late = rewrite("conformance-edit-two", 1, "b4", "Too late.");
    let conflict = c.post(cx.reader(), &changes(TIDE), &late)?.expect(409)?;
    let now = conflict.json()?.at("blocks").at(0).at("text").clone();
    ensure!(now == "Still shown.", "the conflict held {now}");
    found(cx)?;
    let undone = undo(cx, &change)?;
    ensure!(*undone.at("kept") == json!([]), "{undone}");
    let page = c.get(cx.reader(), &format!("{PAGES}/{TIDE}"))?.expect(200)?;
    let page = page.json()?;
    let texts: Vec<&Value> = page
        .at("blocks")
        .as_array()
        .context("no blocks")?
        .iter()
        .map(|b| b.at("text"))
        .collect();
    ensure!(texts.contains(&&json!("A kind no app knows.")), "{page}");
    ensure!(
        *page.at("page").at("chapter") == Value::Null,
        "a source without a place gave {page}"
    );
    let markdown = c.get(cx.reader(), &format!("{PAGES}/{TIDE}/markdown"))?.expect(200)?;
    ensure!(
        markdown
            .header_values("content-type")
            .iter()
            .any(|kind| kind.starts_with("text/markdown")),
        "not Markdown"
    );
    removed(cx)
}

fn found(cx: &Context<'_>) -> anyhow::Result<()> {
    for path in [
        HOME.to_owned(),
        PAGES.to_owned(),
        changes(TIDE),
        format!("{HOME}/books/{}", cx.book),
    ] {
        cx.client.get(cx.reader(), &path)?.expect(200)?;
    }
    for (query, pages) in [
        ("q=still%20shown".to_owned(), vec![TIDE]),
        ("kind=person".to_owned(), vec![KAY]),
        (format!("book={}", cx.book), vec![TIDE]),
        ("q=nowhere".to_owned(), vec![]),
    ] {
        let listed = cx.client.get(cx.reader(), &format!("{PAGES}?{query}"))?.expect(200)?;
        let listed = listed.json()?.at("pages").as_array().context("no pages")?.clone();
        let ids: Vec<&str> = listed.iter().filter_map(|page| page.at("id").as_str()).collect();
        ensure!(ids == pages, "{query} found {ids:?}");
    }
    Ok(())
}

fn removed(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = format!("{PAGES}/{TIDE}");
    let deleted = cx.client.delete(cx.reader(), &path)?.expect(200)?;
    refused(&cx.client.get(cx.reader(), &path)?, 404, "notebook_page_not_found")?;
    undo(cx, &text(deleted.json()?.at("change"), "id")?)?;
    cx.client.get(cx.reader(), &path)?.expect(200)?;
    for page in [TIDE, KAY] {
        cx.client.delete(cx.reader(), &format!("{PAGES}/{page}"))?.expect(200)?;
    }
    Ok(())
}
