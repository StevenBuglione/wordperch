use anyhow::{Context as _, ensure};
use serde_json::{Value, json};

use super::{Context, call, failed, result, token, wrong};
use crate::json::Lookup as _;

pub(super) fn remove_shelf(cx: &Context<'_>, shelf: &Value) -> anyhow::Result<()> {
    let id = shelf.as_str().context("a collection's id")?;
    cx.client
        .delete(cx.reader(), &format!("/api/v2/me/shelves/{id}"))?
        .expect(204)?;
    Ok(())
}

pub(super) fn collections(cx: &Context<'_>) -> anyhow::Result<()> {
    cx.pace("agents", 40)?;
    let (reader, _) = token(cx, false)?;
    let (editor, _) = token(cx, true)?;
    let made = result(&call(
        cx,
        &editor,
        "create_collection",
        &json!({"name": "By lamplight", "description": "For the evening"}),
    )?)?;
    let shelf = made.at("shelf").at("id").clone();
    ensure!(
        made.at("created") == true && made.at("shelf").at("shared") == false,
        "{made}"
    );
    let again = result(&call(
        cx,
        &editor,
        "create_collection",
        &json!({"name": "by lamplight"}),
    )?)?;
    ensure!(
        again.at("created") == false && *again.at("shelf").at("id") == shelf,
        "a second one was made: {again}"
    );
    let book = json!({"shelf_id": shelf, "book_id": cx.book});
    for (tool, changed) in [
        ("add_to_collection", true),
        ("add_to_collection", false),
        ("remove_from_collection", true),
        ("remove_from_collection", false),
        ("add_to_collection", true),
    ] {
        let done = result(&call(cx, &editor, tool, &book)?)?;
        ensure!(done.at("changed") == changed, "{tool}: {done}");
    }
    let listed = result(&call(cx, &reader, "list_shelves", &json!({}))?)?;
    let shelves = listed.at("shelves").as_array().context("the shelves")?;
    ensure!(shelves.iter().any(|kept| *kept.at("id") == shelf), "{listed}");
    let books = result(&call(cx, &reader, "get_shelf", &json!({"shelf_id": shelf}))?)?;
    ensure!(books.at("books").at(0).at("id") == cx.book, "{books}");
    ensure!(books.at("more") == false, "{books}");
    let rest = result(&call(
        cx,
        &reader,
        "get_shelf",
        &json!({"shelf_id": shelf, "offset": 1}),
    )?)?;
    ensure!(*rest.at("books") == json!([]), "{rest}");
    let page = cx
        .client
        .get(cx.reader(), &format!("/api/v2/me/shelves?book={}", cx.book))?
        .expect(200)?;
    ensure!(page.json()?.to_string().contains("By lamplight"), "the reader sees it");
    refused(cx, &reader, &editor, &shelf)?;
    remove_shelf(cx, &shelf)?;
    failed(
        &call(cx, &reader, "get_shelf", &json!({"shelf_id": shelf}))?,
        "shelf_not_found",
    )
}

fn refused(cx: &Context<'_>, reader: &str, editor: &str, shelf: &Value) -> anyhow::Result<()> {
    for tool in [
        "create_collection",
        "add_to_collection",
        "remove_from_collection",
        "start_study_session",
    ] {
        let unknown = call(cx, reader, tool, &json!({}))?;
        ensure!(unknown.json()?.at("error").at("code") == -32_602, "{:?}", unknown.body);
    }
    for tool in ["add_to_collection", "remove_from_collection"] {
        let nowhere = json!({"shelf_id": "no-such-shelf", "book_id": cx.book});
        failed(&call(cx, editor, tool, &nowhere)?, "shelf_not_found")?;
        let nothing = json!({"shelf_id": shelf, "book_id": "nope"});
        failed(&call(cx, editor, tool, &nothing)?, "book_not_found")?;
        wrong(
            &call(cx, editor, tool, &json!({"shelf_id": shelf}))?,
            "book_id is required.",
        )?;
    }
    failed(
        &call(cx, editor, "create_collection", &json!({"name": "By\nlamplight"}))?,
        "invalid_shelf",
    )?;
    wrong(
        &call(cx, reader, "get_shelf", &json!({"shelf_id": shelf, "offset": -1}))?,
        "offset must be from 0 to 100000.",
    )
}

pub(super) fn studying(cx: &Context<'_>) -> anyhow::Result<()> {
    cx.pace("agents", 20)?;
    let (reader, _) = token(cx, false)?;
    let (editor, _) = token(cx, true)?;
    let book = json!({"book_id": cx.book});
    let recap = result(&call(cx, &reader, "recap", &book)?)?;
    ensure!(
        recap.at("bookId") == cx.book && recap.at("allowanceLeft").as_i64().is_some_and(|left| left < 12_000),
        "{recap}"
    );
    failed(
        &call(cx, &reader, "recap", &json!({"book_id": cx.book, "from": 99_999}))?,
        "passage_not_read",
    )?;
    let path = "/api/v2/me/intelligence";
    let accounts = cx.client.get(cx.reader(), path)?.expect(200)?.json()?.clone();
    let quiz = json!({"book_id": cx.book, "questions": 2});
    let first = result(&call(cx, &editor, "start_study_session", &quiz)?)?;
    ensure!(first.at("questions").as_i64().is_some_and(|asked| asked > 0), "{first}");
    let again = result(&call(cx, &editor, "start_study_session", &quiz)?)?;
    ensure!(
        again.at("started") == false && again.at("questions") == first.at("questions"),
        "a second quiz was started: {again}"
    );
    let after = cx.client.get(cx.reader(), path)?.expect(200)?;
    ensure!(*after.json()? == accounts, "starting a quiz changed what AI was used");
    wrong(
        &call(
            cx,
            &editor,
            "start_study_session",
            &json!({"book_id": cx.book, "questions": 11}),
        )?,
        "questions must be from 1 to 10.",
    )?;
    failed(
        &call(cx, &editor, "start_study_session", &json!({"book_id": "nope"}))?,
        "book_not_found",
    )
}

pub(super) fn author(cx: &Context<'_>) -> anyhow::Result<()> {
    cx.pace("agents", 20)?;
    let (editor, _) = token(cx, true)?;
    let passage = json!({"book_id": cx.book, "section": 0, "length": 30});
    let read = result(&call(cx, &editor, "get_passage", &passage)?)?;
    let quote = read.at("text").as_str().context("a passage")?.trim().to_owned();
    let words = json!({"book_id": cx.book, "quote": quote, "note": "Signed, the reader."});
    let note = result(&call(cx, &editor, "create_note", &words)?)?;
    ensure!(note.at("author") == "Conformance editor", "{note}");
    let mut claimed = words;
    if let Some(fields) = claimed.as_object_mut() {
        fields.insert("author".into(), "The reader".into());
    }
    wrong(&call(cx, &editor, "create_note", &claimed)?, "Unknown argument: author")?;
    let id = note.at("id").as_str().context("the note's id")?;
    let page = cx
        .client
        .get(cx.reader(), &format!("/api/v2/books/{}/notes", cx.book))?
        .expect(200)?;
    let shown = page.json()?.to_string();
    ensure!(
        shown.contains(id) && shown.contains(r#""author":"Conformance editor""#),
        "the reader's notebook doesn't name the agent: {shown}"
    );
    cx.client
        .delete(cx.reader(), &format!("/api/v2/notes/{id}"))?
        .expect(204)?;
    Ok(())
}
