use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::{ME, TV, body_refusals, send, signed_out, tv};
use crate::client::{As, NO_ORIGIN};
use crate::json::Lookup as _;
use crate::suite::{Context, refused, text};

pub(super) fn shelves(cx: &Context<'_>) -> anyhow::Result<()> {
    let create = format!("{ME}/shelves");
    body_refusals(cx, cx.reader(), &Method::POST, &create, 20_000, "invalid_shelf")?;
    signed_out(cx, &Method::POST, &create, Some(&json!({"name": "Later"})))?;
    for invalid in [
        json!({"name": " "}),
        json!({"name": "x", "kind": "pile"}),
        json!({"name": "x", "kind": "smart"}),
        json!({"name": "x", "rules": {}}),
        json!({"name": "x", "kind": "smart", "rules": {}, "sort": "manual"}),
        json!({"name": "x", "kind": "smart", "rules": {}, "shared": true}),
        json!({"name": "x", "kind": "smart", "rules": {"minHours": 3, "maxHours": 2}}),
        json!({"name": "x", "kind": "smart", "rules": {"formats": ["scroll"]}}),
        json!({"name": "x", "kind": "smart", "rules": {"genres": ["a", "a"]}}),
        json!({"name": "x", "description": "d".repeat(501)}),
    ] {
        refused(
            &send(cx, Method::POST, cx.reader(), &create, &invalid)?,
            422,
            "invalid_shelf",
        )?;
    }
    let later = send(
        cx,
        Method::POST,
        cx.reader(),
        &create,
        &json!({"name": "  Later  ", "description": "  To read next ", "shared": true}),
    )?
    .expect(200)?;
    let later = text(later.json()?, "id")?;
    let smart = send(
        cx,
        Method::POST,
        cx.reader(),
        &create,
        &json!({"name": "Quick reads", "kind": "smart", "home": true,
            "rules": {"minHours": 0.0001, "maxHours": 2, "states": ["unread"], "addedWithinDays": 30}}),
    )?
    .expect(200)?;
    let smart = text(smart.json()?, "id")?;
    shelf_reads(cx, &later)?;
    shelf_changes(cx, &later, &smart)?;
    shelf_books(cx, &later, &smart)?;
    shelf_order(cx, &later, &smart)?;
    for id in [&later, &smart] {
        let path = format!("{ME}/shelves/{id}");
        refused(
            &cx.client.send(Method::DELETE, cx.reader(), &path, None, &[NO_ORIGIN])?,
            403,
            "untrusted_origin",
        )?;
        signed_out(cx, &Method::DELETE, &path, None)?;
        cx.client.delete(cx.reader(), &path)?.expect(204)?;
        refused(&cx.client.delete(cx.reader(), &path)?, 404, "shelf_not_found")?;
        refused(&cx.client.get(cx.reader(), &path)?, 404, "shelf_not_found")?;
    }
    refused(
        &cx.client.delete(cx.reader(), &format!("{ME}/shelves/short"))?,
        404,
        "shelf_not_found",
    )?;
    Ok(())
}

fn shelf_reads(cx: &Context<'_>, later: &str) -> anyhow::Result<()> {
    let tv = tv(cx)?;
    for (who, base) in [(cx.reader(), ME), (As::Cookie(&tv), TV)] {
        let path = format!("{base}/shelves/{later}");
        signed_out(cx, &Method::GET, &path, None)?;
        let shelf = cx.client.get(who, &path)?.expect(200)?;
        ensure!(
            shelf.json()?.at("mine") == true && shelf.json()?.at("books") == 0,
            "{}",
            shelf.json()?
        );
        for missing in ["short", "order", "shelf-nothing-like-this", &"s".repeat(65)] {
            refused(
                &cx.client.get(who, &format!("{base}/shelves/{missing}"))?,
                404,
                "shelf_not_found",
            )?;
        }
    }
    if let Some(other) = cx.state.get("other") {
        let path = format!("{ME}/shelves/{later}");
        let theirs = cx.client.get(As::Cookie(&other), &path)?.expect(200)?;
        ensure!(theirs.json()?.at("mine") == false, "{}", theirs.json()?);
        refused(
            &send(cx, Method::PUT, As::Cookie(&other), &path, &json!({"name": "Mine now"}))?,
            404,
            "shelf_not_found",
        )?;
        refused(&cx.client.delete(As::Cookie(&other), &path)?, 404, "shelf_not_found")?;
    }
    Ok(())
}

fn shelf_changes(cx: &Context<'_>, later: &str, smart: &str) -> anyhow::Result<()> {
    let path = format!("{ME}/shelves/{later}");
    refused(
        &send(
            cx,
            Method::PUT,
            cx.reader(),
            &format!("{ME}/shelves/short"),
            &json!({"name": "x"}),
        )?,
        404,
        "shelf_not_found",
    )?;
    body_refusals(cx, cx.reader(), &Method::PUT, &path, 20_000, "invalid_shelf")?;
    signed_out(cx, &Method::PUT, &path, Some(&json!({"name": "x"})))?;
    refused(
        &send(
            cx,
            Method::PUT,
            cx.reader(),
            &path,
            &json!({"name": "x", "kind": "smart", "rules": {}}),
        )?,
        422,
        "invalid_shelf",
    )?;
    refused(
        &send(
            cx,
            Method::PUT,
            cx.reader(),
            &format!("{ME}/shelves/shelf-nothing-like-this"),
            &json!({"name": "x"}),
        )?,
        404,
        "shelf_not_found",
    )?;
    let changed = send(
        cx,
        Method::PUT,
        cx.reader(),
        &path,
        &json!({"name": "Later, maybe", "description": "", "sort": "title", "shared": true, "home": true}),
    )?
    .expect(200)?;
    ensure!(changed.json()?.at("description").is_null(), "{}", changed.json()?);
    let rules = json!({"name": "Quick reads", "kind": "smart",
        "rules": {"minHours": 1.5e-7, "maxHours": 12345.5e-1, "authors": ["writer-1"], "ratings": ["loved", "unrated"]}});
    let changed = send(cx, Method::PUT, cx.reader(), &format!("{ME}/shelves/{smart}"), &rules)?.expect(200)?;
    ensure!(changed.json()?.at("books").is_null(), "{}", changed.json()?);
    Ok(())
}

fn shelf_books(cx: &Context<'_>, later: &str, smart: &str) -> anyhow::Result<()> {
    let path = format!("{ME}/shelves/{later}/books");
    refused(
        &send(
            cx,
            Method::POST,
            cx.reader(),
            &format!("{ME}/shelves/short/books"),
            &json!({"add": ["a"]}),
        )?,
        404,
        "shelf_not_found",
    )?;
    body_refusals(cx, cx.reader(), &Method::POST, &path, 200_000, "invalid_shelf")?;
    signed_out(cx, &Method::POST, &path, Some(&json!({"add": ["a"]})))?;
    for invalid in [json!({}), json!({"add": [" "]}), json!({"remove": ["r".repeat(201)]})] {
        refused(
            &send(cx, Method::POST, cx.reader(), &path, &invalid)?,
            422,
            "invalid_shelf",
        )?;
    }
    refused(
        &send(
            cx,
            Method::POST,
            cx.reader(),
            &format!("{ME}/shelves/{smart}/books"),
            &json!({"add": ["a"]}),
        )?,
        422,
        "invalid_shelf",
    )?;
    let book = cx.book;
    let held = send(
        cx,
        Method::POST,
        cx.reader(),
        &path,
        &json!({"add": [book, "gone-book-1", book, "gone-book-2", "gone-book-3"], "remove": ["gone-book-3"]}),
    )?
    .expect(200)?;
    ensure!(held.json()?.at("books") == 3, "{}", held.json()?);
    send(
        cx,
        Method::POST,
        cx.reader(),
        &path,
        &json!({"add": ["gone-book-4"], "remove": ["gone-book-1"]}),
    )?
    .expect(200)?;
    books_order(cx, &path, smart)
}

fn books_order(cx: &Context<'_>, path: &str, smart: &str) -> anyhow::Result<()> {
    let book = cx.book;
    let order = format!("{path}/order");
    refused(
        &send(
            cx,
            Method::PUT,
            cx.reader(),
            &format!("{ME}/shelves/short/books/order"),
            &json!({"ids": ["a"]}),
        )?,
        404,
        "shelf_not_found",
    )?;
    body_refusals(cx, cx.reader(), &Method::PUT, &order, 1_100_000, "invalid_shelf_order")?;
    signed_out(cx, &Method::PUT, &order, Some(&json!({"ids": ["a"]})))?;
    for invalid in [
        json!({"ids": []}),
        json!({"ids": [book, "gone-book-2"]}),
        json!({"ids": [book, "gone-book-2", "gone-book-4", "gone-book-4"]}),
        json!({"ids": [book, "gone-book-2", "gone-book-9"]}),
    ] {
        refused(
            &send(cx, Method::PUT, cx.reader(), &order, &invalid)?,
            422,
            "invalid_shelf_order",
        )?;
    }
    refused(
        &send(
            cx,
            Method::PUT,
            cx.reader(),
            &format!("{ME}/shelves/{smart}/books/order"),
            &json!({"ids": ["a"]}),
        )?,
        422,
        "invalid_shelf_order",
    )?;
    send(
        cx,
        Method::PUT,
        cx.reader(),
        &order,
        &json!({"ids": ["gone-book-4", book, "gone-book-2"]}),
    )?
    .expect(204)?;
    let shelf = cx
        .client
        .get(cx.reader(), path.trim_end_matches("/books"))?
        .expect(200)?;
    ensure!(shelf.json()?.at("books") == 3, "{}", shelf.json()?);
    Ok(())
}

fn shelf_order(cx: &Context<'_>, later: &str, smart: &str) -> anyhow::Result<()> {
    let path = format!("{ME}/shelves/order");
    body_refusals(cx, cx.reader(), &Method::PUT, &path, 20_000, "invalid_shelf_order")?;
    signed_out(cx, &Method::PUT, &path, Some(&json!({"ids": [later]})))?;
    for invalid in [
        json!({"ids": [later]}),
        json!({"ids": [later, smart, "shelf-nothing-like-this"]}),
        json!({"ids": []}),
    ] {
        refused(
            &send(cx, Method::PUT, cx.reader(), &path, &invalid)?,
            422,
            "invalid_shelf_order",
        )?;
    }
    let listed = cx.client.get(cx.reader(), &format!("{ME}/shelves"))?.expect(200)?;
    let mine: Vec<Value> = listed
        .json()?
        .at("mine")
        .as_array()
        .context("no shelves")?
        .iter()
        .map(|s| s.at("id").clone())
        .collect();
    let mut reversed = mine.clone();
    reversed.reverse();
    send(cx, Method::PUT, cx.reader(), &path, &json!({"ids": reversed}))?.expect(204)?;
    send(cx, Method::PUT, cx.reader(), &path, &json!({"ids": mine}))?.expect(204)?;
    Ok(())
}
