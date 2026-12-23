use anyhow::{Context as _, ensure};
use serde_json::json;

use super::shelves::remove_shelf;
use super::{Context, call, failed, result, token};
use crate::json::Lookup as _;

pub(super) fn private_book(cx: &Context<'_>) -> anyhow::Result<()> {
    cx.pace("agents", 40)?;
    let (editor, _) = token(cx, true)?;
    let made = result(&call(cx, &editor, "create_collection", &json!({"name": "Kept apart"}))?)?;
    let shelf = made.at("shelf").at("id").clone();
    let held = json!({"shelf_id": shelf, "book_id": cx.book});
    result(&call(cx, &editor, "add_to_collection", &held)?)?;
    let book = json!({"book_id": cx.book});
    let title = result(&call(cx, &editor, "get_book", &book)?)?.at("title").clone();
    let path = format!("/api/v2/me/books/{}/intelligence", cx.book);
    let change = |revision: i64, on: bool| {
        let change = json!({"revision": revision, "private": on});
        cx.client.put(cx.reader(), &path, &change)
    };
    let mut revision = 0;
    while change(revision, true)?.status == 409 {
        ensure!(revision < 20, "the book's privacy never changed");
        revision += 1;
    }
    let mut told = Vec::new();
    let mut never = Vec::new();
    for tool in [
        "get_book",
        "get_reading_position",
        "list_notes",
        "list_highlights",
        "add_bookmark",
        "recap",
        "start_study_session",
    ] {
        told.push((tool, call(cx, &editor, tool, &book)?));
        never.push(call(cx, &editor, tool, &json!({"book_id": "never-was"}))?);
    }
    let section = json!({"book_id": cx.book, "section": 0});
    told.push(("get_passage", call(cx, &editor, "get_passage", &section)?));
    let note = json!({"book_id": cx.book, "quote": "words nobody wrote here", "note": "x"});
    told.push(("create_note", call(cx, &editor, "create_note", &note)?));
    for tool in ["add_to_collection", "remove_from_collection"] {
        told.push((tool, call(cx, &editor, tool, &held)?));
    }
    let mut listed = vec![call(cx, &editor, "search_library", &json!({"query": title}))?];
    for tool in [
        "search_library",
        "list_notes",
        "list_highlights",
        "get_study_cards",
        "list_shelves",
    ] {
        listed.push(call(cx, &editor, tool, &json!({}))?);
    }
    let kept = result(&call(cx, &editor, "get_shelf", &json!({"shelf_id": shelf}))?)?;
    change(revision + 1, false)?.expect(200)?;
    for ((tool, reply), unknown) in told.iter().zip(&never) {
        let (private, unknown) = (reply.json()?, unknown.json()?);
        ensure!(
            private.at("result") == unknown.at("result"),
            "{tool} tells a private book from one that never was: {private} {unknown}"
        );
    }
    for (tool, reply) in &told {
        failed(reply, "book_not_found").with_context(|| (*tool).to_owned())?;
        let words = reply.json()?.at("result").to_string();
        let named = title.as_str().is_some_and(|title| words.contains(title));
        ensure!(!named, "{tool} names a private book: {words}");
    }
    for reply in &listed {
        let shown = result(reply)?.to_string();
        ensure!(
            !shown.contains(&format!("\"{}\"", cx.book)),
            "a private book is listed: {shown}"
        );
    }
    ensure!(*kept.at("books") == json!([]), "the shelf tells of it: {kept}");
    let back = result(&call(cx, &editor, "get_shelf", &json!({"shelf_id": shelf}))?)?;
    ensure!(back.at("books").at(0).at("id") == cx.book, "the book is back: {back}");
    remove_shelf(cx, &shelf)?;
    let found = result(&call(cx, &editor, "search_library", &json!({"query": title}))?)?;
    ensure!(found.to_string().contains(cx.book), "the book is back: {found}");
    Ok(())
}
