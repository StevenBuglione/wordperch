//! A reader's own things in one book, each behind the book's access check: making and listing notes, a TV's drafts
//! and bookmarks, the notes waiting for review, lending, marks and starting over, finish dates, feedback about a
//! book, and putting a book on reading lists and taking it off. Each route is asked as the reader and, where it has
//! one, as a paired TV; each refusal is asked in the order the server checks.
//!
//! A note or bookmark on a book with no edition yet goes to Kotlin, which prepares the book first: the stand-in's
//! Archive books have none here. A TV is paired once for these scenarios and removed by the last of them. What they
//! make is taken away again, except feedback and finish history, which a reader can't remove.

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::annotations::{pair_tv, signed_out, untrusted};
use super::settings::{body_refusals, send};
use super::{Context, Scenario, refused, text};
use crate::client::As;

const MISSING: &str = "00000000-0000-4000-8000-000000000000";
const ME: &str = "/api/v2/me";
const TV: &str = "/api/v2/display/me";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a TV pairs for a book's own things",
            run: pair,
        },
        Scenario {
            name: "a book's notes and drafts land once",
            run: notes,
        },
        Scenario {
            name: "a book's bookmarks land once",
            run: bookmarks,
        },
        Scenario {
            name: "a book is lent, and lending refuses in order",
            run: lending,
        },
        Scenario {
            name: "a book's marks, starting over and finish dates",
            run: marks,
        },
        Scenario {
            name: "feedback about a book",
            run: feedback,
        },
        Scenario {
            name: "a book goes onto reading lists and off",
            run: lists,
        },
        Scenario {
            name: "the book's TV goes",
            run: unpair,
        },
    ]
}

fn tv(cx: &Context<'_>) -> anyhow::Result<String> {
    cx.state.get("books-tv").context("no TV paired for the book scenarios")
}

fn pair(cx: &Context<'_>) -> anyhow::Result<()> {
    pair_tv(cx, cx.reader(), "books-tv", "books-tv-id")
}

fn unpair(cx: &Context<'_>) -> anyhow::Result<()> {
    let id = cx.state.get("books-tv-id").context("no TV paired")?;
    cx.client
        .delete(cx.reader(), &format!("/api/v2/devices/{id}"))?
        .expect(204)?;
    Ok(())
}

/// The reader as themselves and as their TV, each with the path prefix their routes take.
fn both<'a>(cx: &Context<'a>, tv: &'a str) -> [(As<'a>, &'static str); 2] {
    [(cx.reader(), "/api/v2"), (As::Cookie(tv), "/api/v2/display")]
}

/// A book of the second reader's Archive, which has no edition: the first in the stand-in's "Summer" list.
fn archive_book(cx: &Context<'_>, other: &str) -> anyhow::Result<String> {
    let list = cx.client.get(As::Cookie(other), "/api/v2/me/lists/7")?.expect(200)?;
    list.json()?["books"]
        .as_array()
        .and_then(|b| b.first())
        .map(|b| text(b, "id"))
        .context("the Summer list has no book")?
}

/// Notes that refuse to be made, and why.
fn invalid_notes(href: &str) -> Vec<Value> {
    let base =
        |start: i32, end: i32| json!({"href": href, "start": start, "end": end, "quote": "Mara left", "body": ""});
    let mut invalid = vec![base(-1, 4), base(5, 5), base(0, 20_001)];
    for (key, value) in [
        ("href", json!("")),
        ("quote", json!("   ")),
        ("body", json!("a\u{0}b")),
        ("id", json!("00000000-0000-4000-8000-00000000000A")),
        ("id", json!("short")),
    ] {
        let mut note = base(0, 4);
        note[key] = value;
        invalid.push(note);
    }
    invalid
}

fn notes(cx: &Context<'_>) -> anyhow::Result<()> {
    let (_, href) = cx.chapter()?;
    let tv = tv(cx)?;
    let me = text(cx.client.get(cx.reader(), ME)?.expect(200)?.json()?, "id")?;
    for (n, (who, base)) in both(cx, &tv).into_iter().enumerate() {
        let path = format!("{base}/books/{}/notes", cx.book);
        signed_out(cx, &Method::GET, &path, None)?;
        refused(
            &cx.client.get(who, &format!("{base}/books/{MISSING}/notes"))?,
            404,
            "book_not_found",
        )?;
        let id = format!("00000000-0000-4000-8000-0000000b000{n}");
        let note = json!({"id": id, "href": href, "start": 0, "end": 26, "quote": " Mara left the old iron key ", "body": " Kept "});
        body_refusals(cx, who, &Method::POST, &path, 16_000, "invalid_note")?;
        signed_out(cx, &Method::POST, &path, Some(&note))?;
        for invalid in invalid_notes(&href) {
            refused(&send(cx, Method::POST, who, &path, &invalid)?, 422, "invalid_note")?;
        }
        // A book with no edition: Kotlin's to prepare, which refuses a book the reader can't open.
        let missing = format!("{base}/books/{MISSING}/notes");
        refused(&send(cx, Method::POST, who, &missing, &note)?, 404, "book_not_found")?;
        for (start, end, section) in [(0, 4, "nowhere.xhtml"), (0, 1_000_000, href.as_str())] {
            let off = json!({"href": section, "start": start, "end": end, "quote": "Mara"});
            refused(&send(cx, Method::POST, who, &path, &off)?, 422, "invalid_note")?;
        }
        if n == 0 {
            let wrong = [("X-WordPerch-Reader", "someone-else")];
            refused(
                &cx.client.send(Method::POST, who, &path, Some(&note), &wrong)?,
                403,
                "checkpoint_reader_changed",
            )?;
        }
        let headers = [("X-WordPerch-Reader", me.as_str())];
        let made = cx
            .client
            .send(Method::POST, who, &path, Some(&note), &headers[..1 - n])?;
        let made = made.expect(201)?;
        let again = send(cx, Method::POST, who, &path, &note)?.expect(201)?;
        ensure!(made.json()? == again.json()?, "{} then {}", made.json()?, again.json()?);
        let listed = cx.client.get(who, &path)?.expect(200)?;
        ensure!(listed.json()?.to_string().contains(&id), "{}", listed.json()?);
    }
    drafts(cx, &tv, &href)?;
    reviews(cx)?;
    for n in 0..3 {
        cx.client
            .delete(
                cx.reader(),
                &format!("/api/v2/notes/00000000-0000-4000-8000-0000000b000{n}"),
            )?
            .expect(204)?;
    }
    archive_notes(cx)
}

/// A TV keeps a note for the reader to finish; the note saved with the draft's ID ends it.
fn drafts(cx: &Context<'_>, tv: &str, href: &str) -> anyhow::Result<()> {
    let path = format!("/api/v2/display/books/{}/note-drafts", cx.book);
    let tv = As::Cookie(tv);
    let id = "00000000-0000-4000-8000-0000000b0002";
    let draft =
        json!({"id": id, "href": href, "start": 27, "end": 50, "quote": "a quieter passage here", "body": "Later"});
    body_refusals(cx, tv, &Method::POST, &path, 16_000, "invalid_note")?;
    signed_out(cx, &Method::POST, &path, Some(&draft))?;
    let mut unnamed = draft.clone();
    unnamed["id"] = Value::Null;
    for invalid in invalid_notes(href).into_iter().chain([unnamed]) {
        refused(&send(cx, Method::POST, tv, &path, &invalid)?, 422, "invalid_note")?;
    }
    let missing = format!("/api/v2/display/books/{MISSING}/note-drafts");
    refused(&send(cx, Method::POST, tv, &missing, &draft)?, 404, "book_not_found")?;
    let made = send(cx, Method::POST, tv, &path, &draft)?.expect(201)?;
    let again = send(cx, Method::POST, tv, &path, &draft)?.expect(201)?;
    ensure!(made.json()? == again.json()?, "{} then {}", made.json()?, again.json()?);
    cx.client.get(cx.reader(), "/api/v2/note-drafts")?.expect(200)?;
    send(
        cx,
        Method::POST,
        cx.reader(),
        &format!("/api/v2/books/{}/notes", cx.book),
        &draft,
    )?
    .expect(201)?;
    // The note ended the draft; the same ID drafted again answers with nothing new.
    send(cx, Method::POST, tv, &path, &draft)?.expect(201)?;
    let left = cx.client.get(cx.reader(), "/api/v2/note-drafts")?.expect(200)?;
    ensure!(
        left.json()?["drafts"].as_array().is_some_and(Vec::is_empty),
        "{}",
        left.json()?
    );
    Ok(())
}

/// Notes a replaced file lost the passage of: none here, so each list is empty.
fn reviews(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = format!("/api/v2/books/{}/notes/review", cx.book);
    signed_out(cx, &Method::GET, &path, None)?;
    refused(
        &cx.client
            .get(cx.reader(), &format!("/api/v2/books/{MISSING}/notes/review"))?,
        404,
        "book_not_found",
    )?;
    let found = cx.client.get(cx.reader(), &path)?.expect(200)?;
    ensure!(found.json()? == &json!({"reviews": []}), "{}", found.json()?);
    Ok(())
}

/// The second reader's Archive book has no edition: Kotlin prepares it, or says why it can't.
fn archive_notes(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(other) = cx.state.get("other") else {
        return Ok(());
    };
    let book = archive_book(cx, &other)?;
    let who = As::Cookie(&other);
    cx.client
        .get(who, &format!("/api/v2/books/{book}/notes"))?
        .expect(200)?;
    cx.client
        .get(who, &format!("/api/v2/books/{book}/bookmarks"))?
        .expect(200)?;
    let note = json!({"href": "chapter.xhtml", "start": 0, "end": 4, "quote": "Mara"});
    let made = send(cx, Method::POST, who, &format!("/api/v2/books/{book}/notes"), &note)?;
    ensure!(
        made.status >= 400,
        "a note on a book that can't be prepared: {}",
        made.status
    );
    let mark = json!({"href": "chapter.xhtml", "offset": 0, "excerpt": "Mara"});
    let marked = send(cx, Method::POST, who, &format!("/api/v2/books/{book}/bookmarks"), &mark)?;
    ensure!(
        marked.status >= 400,
        "a bookmark on a book that can't be prepared: {}",
        marked.status
    );
    Ok(())
}

fn bookmarks(cx: &Context<'_>) -> anyhow::Result<()> {
    let (_, href) = cx.chapter()?;
    let tv = tv(cx)?;
    for (n, (who, base)) in both(cx, &tv).into_iter().enumerate() {
        let path = format!("{base}/books/{}/bookmarks", cx.book);
        signed_out(cx, &Method::GET, &path, None)?;
        refused(
            &cx.client.get(who, &format!("{base}/books/{MISSING}/bookmarks"))?,
            404,
            "book_not_found",
        )?;
        let mark = json!({"href": href, "offset": 11 + n, "excerpt": "  The\n\tlantern   burned "});
        body_refusals(cx, who, &Method::POST, &path, 4_000, "invalid_bookmark")?;
        signed_out(cx, &Method::POST, &path, Some(&mark))?;
        for invalid in [
            json!({"href": "", "offset": 0, "excerpt": "x"}),
            json!({"href": href, "offset": -1, "excerpt": "x"}),
            json!({"href": href, "offset": 0, "excerpt": " \n "}),
            json!({"href": href, "offset": 0, "excerpt": "x".repeat(401)}),
            json!({"href": href, "offset": 0, "excerpt": "a\u{0}b"}),
            json!({"href": "nowhere.xhtml", "offset": 0, "excerpt": "x"}),
            json!({"href": "pdf-page-0001", "offset": 0, "excerpt": "x"}),
            json!({"href": href, "offset": 1_000_000, "excerpt": "x"}),
        ] {
            refused(&send(cx, Method::POST, who, &path, &invalid)?, 422, "invalid_bookmark")?;
        }
        let missing = format!("{base}/books/{MISSING}/bookmarks");
        refused(&send(cx, Method::POST, who, &missing, &mark)?, 404, "book_not_found")?;
        let made = send(cx, Method::POST, who, &path, &mark)?.expect(201)?;
        let again = send(cx, Method::POST, who, &path, &mark)?.expect(201)?;
        ensure!(made.json()? == again.json()?, "{} then {}", made.json()?, again.json()?);
        let listed = cx.client.get(who, &path)?.expect(200)?;
        ensure!(
            listed.json()?["bookmarks"].as_array().is_some_and(|b| b.len() == 1),
            "{}",
            listed.json()?
        );
        cx.client
            .delete(cx.reader(), &format!("/api/v2/bookmarks/{}", text(made.json()?, "id")?))?
            .expect(204)?;
    }
    Ok(())
}

/// Lending's refusals in order, then a loan as each reader sees it.
fn lending(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = format!("/api/v2/books/{}/loans", cx.book);
    signed_out(cx, &Method::GET, &path, None)?;
    refused(
        &cx.client.get(cx.reader(), &format!("/api/v2/books/{MISSING}/loans"))?,
        404,
        "book_not_found",
    )?;
    cx.client.get(cx.reader(), &path)?.expect(200)?;
    body_refusals(cx, cx.reader(), &Method::POST, &path, 1_000, "invalid_loan")?;
    signed_out(cx, &Method::POST, &path, Some(&json!({"borrower": "someone"})))?;
    let me = text(cx.client.get(cx.reader(), ME)?.expect(200)?.json()?, "id")?;
    for borrower in [String::new(), "b".repeat(65), me, "nobody-here".to_owned()] {
        refused(
            &send(cx, Method::POST, cx.reader(), &path, &json!({"borrower": borrower}))?,
            422,
            "invalid_loan",
        )?;
    }
    let Some(other) = cx.state.get("other") else {
        return Ok(());
    };
    let borrower = text(cx.client.get(As::Cookie(&other), ME)?.expect(200)?.json()?, "id")?;
    let ask = json!({"borrower": borrower});
    let missing = format!("/api/v2/books/{MISSING}/loans");
    refused(
        &send(cx, Method::POST, cx.reader(), &missing, &ask)?,
        404,
        "book_not_found",
    )?;
    let owner = cx.owner_cookie();
    let settings = "/api/v2/admin/settings";
    send(
        cx,
        Method::PUT,
        As::Cookie(&owner),
        settings,
        &json!({"lending": false}),
    )?
    .expect(200)?;
    refused(&send(cx, Method::POST, cx.reader(), &path, &ask)?, 403, "lending_off")?;
    let off = cx.client.get(cx.reader(), &path)?.expect(200)?;
    ensure!(off.json()?["enabled"] == false, "{}", off.json()?);
    send(cx, Method::PUT, As::Cookie(&owner), settings, &json!({"lending": true}))?.expect(200)?;
    let made = send(cx, Method::POST, cx.reader(), &path, &ask)?.expect(201)?;
    let loan = made.json()?["lent"][0]["id"].as_str().context("no loan")?.to_owned();
    refused(&send(cx, Method::POST, cx.reader(), &path, &ask)?, 409, "loan_exists")?;
    // The borrower's view of the loan is read from the database alone; their notes are the lender's access.
    let theirs = cx.client.get(As::Cookie(&other), &path)?.expect(200)?;
    ensure!(theirs.json()?["borrowed"]["canRenew"] == true, "{}", theirs.json()?);
    cx.client
        .get(As::Cookie(&other), &format!("/api/v2/books/{}/notes", cx.book))?
        .expect(200)?;
    cx.client
        .delete(cx.reader(), &format!("/api/v2/loans/{loan}"))?
        .expect(204)?;
    refused(&cx.client.get(As::Cookie(&other), &path)?, 404, "book_not_found")
}

fn marks(cx: &Context<'_>) -> anyhow::Result<()> {
    let tv = tv(cx)?;
    for (who, base) in [(cx.reader(), ME), (As::Cookie(&tv), TV)] {
        let display = base == TV;
        let path = format!("{base}/books/{}/marks", cx.book);
        let long = format!("{base}/books/{}/marks", "b".repeat(65));
        refused(&send(cx, Method::PUT, who, &long, &json!({}))?, 404, "book_not_found")?;
        body_refusals(cx, who, &Method::PUT, &path, 1_000, "invalid_preferences")?;
        signed_out(cx, &Method::PUT, &path, Some(&json!({"hidden": false})))?;
        refused(
            &send(cx, Method::PUT, who, &path, &json!({"rating": "great"}))?,
            422,
            "invalid_preferences",
        )?;
        // A TV marks without the book's access check. A finish is kept with the time it was marked, so only a book
        // whose finish dates aren't read below is marked finished.
        let unknown = format!("{base}/books/{MISSING}/marks");
        let missing = send(cx, Method::PUT, who, &unknown, &json!({"finished": true, "next": true}))?;
        if display {
            missing.expect(200)?;
            send(cx, Method::PUT, who, &unknown, &json!({"finished": false}))?.expect(200)?;
        } else {
            refused(&missing, 404, "book_not_found")?;
        }
        for change in [
            json!({"rating": "loved", "hidden": true, "next": true}),
            json!({"rating": "", "hidden": false, "next": false, "finished": false}),
        ] {
            send(cx, Method::PUT, who, &path, &change)?.expect(200)?;
        }
        start_over(cx, who, base)?;
    }
    finishes(cx)
}

/// Starting over refuses in order and is never private.
fn start_over(cx: &Context<'_>, who: As<'_>, base: &str) -> anyhow::Result<()> {
    let path = format!("{base}/books/{}/start-over", cx.book);
    if base == ME {
        untrusted(cx, Method::POST, &path, None)?;
    }
    refused(
        &cx.client.send(
            Method::POST,
            who,
            &format!("{base}/books/{}/start-over", "b".repeat(65)),
            None,
            &[],
        )?,
        404,
        "book_not_found",
    )?;
    signed_out(cx, &Method::POST, &path, None)?;
    let missing = cx.client.send(
        Method::POST,
        who,
        &format!("{base}/books/{MISSING}/start-over"),
        None,
        &[],
    )?;
    if base == TV {
        missing.expect(204)?;
    } else {
        refused(&missing, 404, "book_not_found")?;
    }
    cx.client.send(Method::POST, who, &path, None, &[])?.expect(204)?;
    Ok(())
}

/// Finish dates are added, moved and removed; only an added one needs the book open.
fn finishes(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = format!("{ME}/stats/finishes");
    let book = cx.book;
    body_refusals(cx, cx.reader(), &Method::POST, &path, 1_000, "invalid_finish")?;
    signed_out(
        cx,
        &Method::POST,
        &path,
        Some(&json!({"bookId": book, "to": 1_600_000_000})),
    )?;
    for invalid in [
        json!({"bookId": "", "to": 1_600_000_000}),
        json!({"bookId": "b".repeat(201), "to": 1_600_000_000}),
        json!({"bookId": book}),
        json!({"bookId": book, "to": -3_000_000_000_i64}),
        json!({"bookId": book, "to": 99_999_999_999_i64}),
        json!({"bookId": book, "at": 1_500_000_000}),
        json!({"bookId": MISSING, "at": 1_500_000_000, "to": 1_500_000_001}),
    ] {
        refused(
            &send(cx, Method::POST, cx.reader(), &path, &invalid)?,
            422,
            "invalid_finish",
        )?;
    }
    refused(
        &send(
            cx,
            Method::POST,
            cx.reader(),
            &path,
            &json!({"bookId": MISSING, "to": 1_600_000_000}),
        )?,
        404,
        "book_not_found",
    )?;
    for (change, status) in [
        (json!({"bookId": book, "to": 1_600_000_000}), 200),
        (json!({"bookId": book, "to": 1_600_000_000}), 409),
        (json!({"bookId": book, "to": 1_600_172_800}), 200),
        (json!({"bookId": book, "at": 1_600_172_800, "to": 1_600_000_000}), 409),
        (json!({"bookId": book, "at": 1_600_000_000, "to": 1_600_086_400}), 200),
        (json!({"bookId": book, "at": 1_600_086_400}), 200),
        (json!({"bookId": book, "at": 1_600_172_800}), 200),
    ] {
        send(cx, Method::POST, cx.reader(), &path, &change)?.expect(status)?;
    }
    Ok(())
}

fn feedback(cx: &Context<'_>) -> anyhow::Result<()> {
    let tv = tv(cx)?;
    for (who, base) in [(cx.reader(), ME), (As::Cookie(&tv), TV)] {
        let path = format!("{base}/feedback");
        body_refusals(cx, who, &Method::POST, &path, 16_000, "invalid_feedback")?;
        signed_out(cx, &Method::POST, &path, Some(&json!({"kind": "idea", "body": "x"})))?;
        for invalid in [
            json!({"kind": "rant", "body": "x"}),
            json!({"kind": "idea", "body": "  "}),
            json!({"kind": "idea", "body": "a\u{0}b"}),
            json!({"kind": "book", "body": "x"}),
            json!({"kind": "idea", "body": "x", "diagnostics": "d".repeat(8_001)}),
        ] {
            refused(&send(cx, Method::POST, who, &path, &invalid)?, 422, "invalid_feedback")?;
        }
        // A reader's book is checked before the feedback; a TV's isn't.
        let blank = send(
            cx,
            Method::POST,
            who,
            &path,
            &json!({"kind": "book", "body": "x", "bookId": " "}),
        )?;
        if base == TV {
            refused(&blank, 422, "invalid_feedback")?;
        } else {
            refused(&blank, 404, "book_not_found")?;
        }
        let about = |book: &str| json!({"kind": "book", "body": " The cover is upside down ", "bookId": book});
        // Each report in a second of its own: Admin lists them newest first by the second alone, so two in one second
        // on one server and across two on the other would list in another order.
        super::jobs::next_second();
        let missing = send(cx, Method::POST, who, &path, &about(MISSING))?;
        if base == TV {
            missing.expect(201)?;
        } else {
            refused(&missing, 404, "book_not_found")?;
        }
        super::jobs::next_second();
        send(cx, Method::POST, who, &path, &about(cx.book))?.expect(201)?;
    }
    Ok(())
}

/// The second reader's lists, in the stand-in's Archive; then the first reader's, whose Kavita has none.
fn lists(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(other) = cx.state.get("other") else {
        return Ok(());
    };
    let who = As::Cookie(&other);
    let book = archive_book(cx, &other)?;
    let path = format!("{ME}/books/{book}/lists");
    let long = format!("{ME}/books/{}/lists", "b".repeat(65));
    refused(
        &send(cx, Method::POST, who, &long, &json!({"listId": 8}))?,
        404,
        "book_not_found",
    )?;
    body_refusals(cx, who, &Method::POST, &path, 1_000, "invalid_list")?;
    signed_out(cx, &Method::POST, &path, Some(&json!({"listId": 8})))?;
    for invalid in [
        json!({}),
        json!({"listId": 8, "title": "Both"}),
        json!({"title": "   "}),
        json!({"title": "t".repeat(121)}),
        json!({"title": "a\u{7}b"}),
    ] {
        refused(&send(cx, Method::POST, who, &path, &invalid)?, 422, "invalid_list")?;
    }
    let missing = format!("{ME}/books/{MISSING}/lists");
    refused(
        &send(cx, Method::POST, who, &missing, &json!({"listId": 8}))?,
        404,
        "book_not_found",
    )?;
    for add in [
        json!({"listId": 7}),
        json!({"listId": "8"}),
        json!({"listId": 9, "title": null}),
        json!({"title": "  Rainy days  "}),
        json!({"listId": "abc"}),
        json!({"listId": 8.5}),
    ] {
        send(cx, Method::POST, who, &path, &add)?;
    }
    for list in ["7", "abc", "%01"] {
        let gone = format!("{path}/{list}");
        if list == "7" {
            refused(
                &cx.client
                    .send(Method::DELETE, who, &gone, None, &[crate::client::NO_ORIGIN])?,
                403,
                "untrusted_origin",
            )?;
            signed_out(cx, &Method::DELETE, &gone, None)?;
            refused(&cx.client.delete(who, &format!("{long}/7"))?, 404, "book_not_found")?;
        }
        cx.client.delete(who, &gone)?;
    }
    let mine = format!("{ME}/books/{}/lists", cx.book);
    send(cx, Method::POST, cx.reader(), &mine, &json!({"listId": 7}))?.expect(200)?;
    cx.client.delete(cx.reader(), &format!("{mine}/7"))?.expect(200)?;
    Ok(())
}
