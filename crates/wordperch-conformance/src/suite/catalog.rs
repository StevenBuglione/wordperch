//! A reader's library as the catalogue holds it: what they may do, their keys' libraries, drafts and suggestions in
//! the books they can see, and the catalogue's books, series, authors, shelves and reading lists, each asked as the
//! reader and, where it has one, as a paired TV. Each refusal is asked in the order the server checks.
//!
//! Every read first reaches the reader's Kavita account, which may queue their catalogue sync; the scenarios read
//! the jobs back only once nothing runs, so both servers' queues compare alike.

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::json;

use super::annotations::pair_tv;
use super::settings::{body_refusals, send};
use super::{Context, Scenario, refused, seeded, text};
use crate::client::{As, Reply};

const MISSING: &str = "00000000-0000-4000-8000-000000000000";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "the reader's capabilities, keys, drafts and suggestions",
            run: reader_reads,
        },
        Scenario {
            name: "the reader's catalogue syncs and a TV pairs to browse it",
            run: synced,
        },
        Scenario {
            name: "the catalogue's books page, sort, filter and search",
            run: books,
        },
        Scenario {
            name: "series and writers, and one of each",
            run: groups,
        },
        Scenario {
            name: "shelves narrow the catalogue, smart shelves preview, reading lists",
            run: shelves_and_lists,
        },
    ]
}

/// The TV paired for the catalogue scenarios.
fn tv(cx: &Context<'_>) -> anyhow::Result<String> {
    cx.state
        .get("catalog-tv")
        .context("no TV paired for the catalogue scenarios")
}

/// The reader who browses: the one admitted earlier, whose library (the stand-in's Archive) holds the synthetic
/// catalogue.
fn browser(cx: &Context<'_>) -> anyhow::Result<String> {
    cx.state
        .get("other")
        .context("the admission scenario admitted no second reader")
}

/// The reader as themselves and as their TV, each with the path prefix their routes take.
fn both(cx: &Context<'_>, tv: &str) -> anyhow::Result<Vec<(String, &'static str)>> {
    Ok(vec![(browser(cx)?, "/api/v2"), (tv.to_owned(), "/api/v2/display")])
}

/// Waits, unrecorded, until the reader's catalogue sync has finished and no sync is left to run, so every later
/// read takes the catalogue's path on both servers.
fn synced(cx: &Context<'_>) -> anyhow::Result<()> {
    let other = browser(cx)?;
    cx.client.wait_for(As::Cookie(&other), "/api/v2/books", 90, |reply| {
        reply.status == 200 && reply.json().is_ok_and(|b| b["counts"].is_object())
    })?;
    cx.client
        .wait_for(As::Cookie(&cx.owner_cookie()), "/api/v2/admin/jobs", 60, |reply| {
            reply.json().is_ok_and(|jobs| {
                jobs["jobs"].as_array().is_some_and(|jobs| {
                    jobs.iter()
                        .all(|j| j["kind"] != "catalog_sync" || j["state"] == "done" || seeded(j))
                })
            })
        })?;
    pair_tv(cx, As::Cookie(&other), "catalog-tv", "catalog-tv-id")
}

fn ids(reply: &Reply) -> anyhow::Result<Vec<String>> {
    reply.json()?["books"]
        .as_array()
        .context("no books")?
        .iter()
        .map(|b| text(b, "id"))
        .collect()
}

/// Every page of `path` through its cursors; the pages' sizes.
fn pages(cx: &Context<'_>, who: As<'_>, path: &str) -> anyhow::Result<Vec<usize>> {
    let join = if path.contains('?') { '&' } else { '?' };
    let mut sizes = Vec::new();
    let mut next = cx.client.get(who, path)?.expect(200)?;
    loop {
        sizes.push(next.json()?["books"].as_array().map_or(0, Vec::len));
        let Some(cursor) = next.json()?["nextCursor"].as_str().map(str::to_owned) else {
            return Ok(sizes);
        };
        ensure!(sizes.len() < 5, "{path} pages on and on");
        next = cx
            .client
            .get(who, &format!("{path}{join}cursor={cursor}"))?
            .expect(200)?;
    }
}

fn books(cx: &Context<'_>) -> anyhow::Result<()> {
    let tv = tv(cx)?;
    let mut cursors = Vec::new();
    for (cookie, base) in both(cx, &tv)? {
        let who = As::Cookie(&cookie);
        let path = format!("{base}/books");
        signed_out(cx, &path)?;
        let first = cx.client.get(who, &path)?.expect(200)?;
        ensure!(first.json()?["counts"]["all"] == 64, "{}", first.json()?["counts"]);
        ensure!(
            first.json()?["libraries"] == json!(["Archive"]),
            "{}",
            first.json()?["libraries"]
        );
        cursors.push(
            first.json()?["nextCursor"]
                .as_str()
                .context("one page only")?
                .to_owned(),
        );
        let sizes = pages(cx, who, &path)?;
        ensure!(sizes == [30, 30, 4], "the pages hold {sizes:?}");
        for query in [
            "sort=title",
            "sort=author",
            "status=reading",
            "status=finished",
            "status=unread&sort=title",
            "query=harbour",
            "query=%C3%A1rbol",
            "query=fennel%20fog",
            "query=%20%20",
            "query=har&sort=author",
            "author=13",
            "author=18&sort=title",
            "series=2",
            "series=3&status=finished",
            "author=999",
            "wpm=300",
        ] {
            pages(cx, who, &format!("{path}?{query}"))?;
        }
        book_refusals(cx, who, &path)?;
    }
    // A cursor is the reader's own: a TV can't continue the reader's list, another reader can't, nor can another
    // list.
    let other = browser(cx)?;
    for (who, target) in [
        (As::Cookie(&tv), format!("/api/v2/display/books?cursor={}", cursors[0])),
        (cx.reader(), format!("/api/v2/books?cursor={}", cursors[0])),
        (
            As::Cookie(&other),
            format!("/api/v2/books?sort=title&cursor={}", cursors[0]),
        ),
        (As::Cookie(&other), format!("/api/v2/books?cursor={}", cursors[1])),
    ] {
        refused(&cx.client.get(who, &target)?, 422, "invalid_catalog_cursor")?;
    }
    // The same list, asked in other words, continues.
    cx.client
        .get(
            As::Cookie(&other),
            &format!("/api/v2/books?status=all&sort=added&cursor={}", cursors[0]),
        )?
        .expect(200)?;
    Ok(())
}

/// What a shelf can't be asked for, in the order the server checks.
fn book_refusals(cx: &Context<'_>, who: As<'_>, path: &str) -> anyhow::Result<()> {
    for query in [
        "status=bogus".to_owned(),
        "sort=shelf".to_owned(),
        "sort=rating".to_owned(),
        format!("query={}", "q".repeat(101)),
        "author=".to_owned(),
        "series=a%01b".to_owned(),
        "wpm=59".to_owned(),
        "wpm=fast&shelf=shelf-aaaaaaaaaaaaaaaa".to_owned(),
        "shelf=short".to_owned(),
        format!("cursor={}", "A".repeat(1025)),
        "status=bogus&cursor=x".to_owned(),
    ] {
        refused(
            &cx.client.get(who, &format!("{path}?{query}"))?,
            422,
            "invalid_catalog_query",
        )?;
    }
    for cursor in [
        "x",
        &"A".repeat(30),
        &"A".repeat(1024),
        "live.AAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        "a.b",
    ] {
        refused(
            &cx.client.get(who, &format!("{path}?cursor={cursor}"))?,
            422,
            "invalid_catalog_cursor",
        )?;
    }
    refused(
        &cx.client.get(who, &format!("{path}?shelf=shelf-nothing-like-this"))?,
        404,
        "shelf_not_found",
    )
}

fn groups(cx: &Context<'_>) -> anyhow::Result<()> {
    let tv = tv(cx)?;
    for (cookie, base) in both(cx, &tv)? {
        let who = As::Cookie(&cookie);
        for path in ["series", "authors", "series/2", "authors/13"] {
            signed_out(cx, &format!("{base}/{path}"))?;
        }
        let series = cx.client.get(who, &format!("{base}/series"))?.expect(200)?;
        ensure!(
            series.json()?["series"].as_array().is_some_and(|s| s.len() == 8),
            "the series of several books: {}",
            series.json()?
        );
        cx.client.get(who, &format!("{base}/authors"))?.expect(200)?;
        for id in ["2", "3", "4", "10", "41"] {
            cx.client.get(who, &format!("{base}/series/{id}"))?.expect(200)?;
        }
        for id in ["13", "18", "11"] {
            cx.client.get(who, &format!("{base}/authors/{id}"))?.expect(200)?;
        }
        for (path, code) in [
            ("series/999", "series_not_found"),
            ("series/1", "series_not_found"),
            ("series/2x", "series_not_found"),
            ("series/%01", "series_not_found"),
            ("series/@nowhere", "series_not_found"),
            ("authors/999", "author_not_found"),
            ("authors/%01", "author_not_found"),
        ] {
            refused(&cx.client.get(who, &format!("{base}/{path}"))?, 404, code)?;
        }
    }
    let other = browser(cx)?;
    let gaps = cx.client.get(As::Cookie(&other), "/api/v2/series/2")?.expect(200)?;
    ensure!(gaps.json()?["missing"] == json!([3, 6]), "{}", gaps.json()?);
    // A reader who hides missing volumes sees none.
    let preferences = "/api/v2/me/preferences";
    for value in ["hide", "show"] {
        let change = json!({"values": {"library.missingVolumes": value}});
        send(cx, Method::PUT, As::Cookie(&other), preferences, &change)?.expect(200)?;
        cx.client.get(As::Cookie(&other), "/api/v2/series/2")?.expect(200)?;
    }
    // The first reader's library has its own series and writers.
    for path in ["series", "authors", "series/1", "series/2", "authors/13"] {
        cx.client.get(cx.reader(), &format!("/api/v2/{path}"))?;
    }
    Ok(())
}

fn shelves_and_lists(cx: &Context<'_>) -> anyhow::Result<()> {
    let tv = tv(cx)?;
    let shelves = "/api/v2/me/shelves";
    let other = browser(cx)?;
    let me = As::Cookie(&other);
    let some = ids(&cx.client.get(me, "/api/v2/books?sort=title")?.expect(200)?)?;
    let pile = text(
        send(
            cx,
            Method::POST,
            me,
            shelves,
            &json!({"name": "Pile", "sort": "manual"}),
        )?
        .expect(200)?
        .json()?,
        "id",
    )?;
    send(
        cx,
        Method::POST,
        me,
        &format!("{shelves}/{pile}/books"),
        &json!({"add": [&some[5], &some[1], &some[9]]}),
    )?
    .expect(200)?;
    let rules = json!({"genres": ["fantasy"], "states": ["unread", "finished"]});
    let smart = text(
        send(
            cx,
            Method::POST,
            me,
            shelves,
            &json!({"name": "Fantasy", "kind": "smart", "rules": rules}),
        )?
        .expect(200)?
        .json()?,
        "id",
    )?;
    for (cookie, base) in both(cx, &tv)? {
        let who = As::Cookie(&cookie);
        for query in [
            format!("shelf={pile}"),
            format!("shelf={pile}&sort=title"),
            format!("shelf={pile}&status=reading"),
            format!("shelf={smart}"),
            format!("shelf={smart}&wpm=300&sort=author"),
            format!("shelf={smart}&query=harbour"),
        ] {
            pages(cx, who, &format!("{base}/books?{query}"))?;
        }
        let path = format!("{base}/me/shelves");
        signed_out(cx, &path)?;
        let listed = cx.client.get(who, &path)?.expect(200)?;
        ensure!(
            listed.json()?["libraries"] == json!([{"id": "2", "name": "Archive"}]),
            "{}",
            listed.json()?
        );
        for query in [
            format!("?book={}", some[5]),
            "?book=".to_owned(),
            format!("?book={}", "b".repeat(201)),
        ] {
            cx.client.get(who, &format!("{path}{query}"))?.expect(200)?;
        }
        lists(cx, who, base, &some)?;
    }
    previews(cx)?;
    for id in [&pile, &smart] {
        cx.client.delete(me, &format!("{shelves}/{id}"))?.expect(204)?;
    }
    let id = cx.state.get("catalog-tv-id").context("no TV paired")?;
    cx.client.delete(me, &format!("/api/v2/devices/{id}"))?.expect(204)?;
    Ok(())
}

fn lists(cx: &Context<'_>, who: As<'_>, base: &str, some: &[String]) -> anyhow::Result<()> {
    let path = format!("{base}/me/lists");
    signed_out(cx, &path)?;
    signed_out(cx, &format!("{path}/7"))?;
    let all = cx.client.get(who, &path)?.expect(200)?;
    ensure!(
        all.json()?["lists"].as_array().is_some_and(|l| l.len() == 3),
        "{}",
        all.json()?
    );
    for query in [
        format!("?book={}", cx.book),
        format!("?book={}", some[0]),
        "?book=".to_owned(),
        format!("?book={}", "b".repeat(65)),
    ] {
        cx.client.get(who, &format!("{path}{query}"))?.expect(200)?;
    }
    refused(
        &cx.client.get(who, &format!("{path}?book={MISSING}"))?,
        404,
        "book_not_found",
    )?;
    for id in ["7", "8", "9"] {
        cx.client.get(who, &format!("{path}/{id}"))?.expect(200)?;
    }
    for id in ["404", "%01", "x"] {
        refused(&cx.client.get(who, &format!("{path}/{id}"))?, 404, "list_not_found")?;
    }
    Ok(())
}

/// A smart shelf's preview, while the reader writes its rules.
fn previews(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = "/api/v2/me/shelves/preview";
    let other = browser(cx)?;
    let me = As::Cookie(&other);
    body_refusals(cx, me, &Method::POST, path, 20_000, "invalid_shelf")?;
    for rules in [
        json!({}),
        json!({"genres": ["Poetry"]}),
        json!({"authors": ["13", "18"], "states": ["unread"]}),
        json!({"series": ["2", "@nowhere"]}),
        json!({"minHours": 1, "maxHours": 3}),
        json!({"formats": ["epub"], "ratings": ["unrated"]}),
        json!({"libraries": ["1"], "addedWithinDays": 36500}),
    ] {
        for query in ["", "?wpm=600", "?wpm=fast"] {
            send(cx, Method::POST, me, &format!("{path}{query}"), &rules)?.expect(200)?;
        }
    }
    refused(
        &send(cx, Method::POST, me, path, &json!({"formats": ["scroll"]}))?,
        422,
        "invalid_shelf",
    )?;
    // The first reader's library has no Fantasy.
    let none = send(cx, Method::POST, cx.reader(), path, &json!({"genres": ["Fantasy"]}))?.expect(200)?;
    ensure!(none.json()? == &json!({"books": 0, "sample": []}), "{}", none.json()?);
    for who in [
        As::Nobody,
        As::Cookie("wordperch-reader=forged"),
        As::Cookie("wordperch-reader=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"),
    ] {
        refused(&send(cx, Method::POST, who, path, &json!({}))?, 401, "sign_in_required")?;
    }
    Ok(())
}

/// Nobody, a malformed cookie and a well-formed one that signs nobody in.
fn signed_out(cx: &Context<'_>, path: &str) -> anyhow::Result<()> {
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
            &cx.client.send(Method::GET, who, path, None, &[])?,
            401,
            "sign_in_required",
        )?;
    }
    Ok(())
}

fn reader_reads(cx: &Context<'_>) -> anyhow::Result<()> {
    let capabilities = cx.client.get(cx.reader(), "/api/v2/reader/capabilities")?.expect(200)?;
    ensure!(
        capabilities.json()?["canBrowse"] == true,
        "the reader can't browse: {}",
        capabilities.json()?
    );
    if let Some(other) = cx.state.get("other") {
        cx.client
            .get(As::Cookie(&other), "/api/v2/reader/capabilities")?
            .expect(200)?;
        cx.client.get(As::Cookie(&other), "/api/v2/me/keys")?.expect(200)?;
    }
    let keys = cx.client.get(cx.reader(), "/api/v2/me/keys")?.expect(200)?;
    ensure!(
        keys.json()?["libraries"].as_array().is_some_and(|l| !l.is_empty()),
        "a key can't be limited to any library: {}",
        keys.json()?
    );
    cx.client.get(cx.reader(), "/api/v2/note-drafts")?.expect(200)?;
    for query in [
        String::new(),
        format!("?book={}", cx.book),
        "?book=".to_owned(),
        format!("?book={}", "b".repeat(65)),
        "?book=00000000-0000-0000-0000-000000000000".to_owned(),
    ] {
        cx.client
            .get(cx.reader(), &format!("/api/v2/notes/suggestions{query}"))?
            .expect(200)?;
    }
    for path in [
        "/api/v2/reader/capabilities",
        "/api/v2/me/keys",
        "/api/v2/note-drafts",
        "/api/v2/notes/suggestions",
    ] {
        signed_out(cx, path)?;
    }
    Ok(())
}
