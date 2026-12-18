//! A book's own routes (M10 S5c): the book as a shelf lists it, its page for the reader and their TV, the issue
//! after it in its series with the missing ones skipped, a TV opening it, and counting everything before the
//! reader's place as read. The second reader browses the stand-in's Archive, whose series 2 has volumes 1, 2, 4 and
//! 5; the first reader's book is the prepared one. Each refusal is asked in the order the server checks. Late, the
//! first reader lends their book to the second, who reads it through the lender's access (M10 S8b).

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::annotations::pair_tv;
use super::settings::send;
use super::{Context, Scenario, mcp, refused, text};
use crate::client::{As, NO_ORIGIN, Reply};

const MISSING: &str = "00000000-0000-4000-8000-000000000000";
const ELSEWHERE: (&str, &str) = ("Origin", "https://elsewhere.example");

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a book's page, for the reader and their TV",
            run: pages,
        },
        Scenario {
            name: "the issue after a book, and the ones missing before it",
            run: next_issues,
        },
        Scenario {
            name: "a TV opens a book",
            run: opens,
        },
        Scenario {
            name: "counting read up to the reader's place is refused in order",
            run: read_to_place_refusals,
        },
    ]
}

/// Late: it counts the first reader's reading, which earlier scenarios read.
pub(super) fn late_scenario() -> Scenario {
    Scenario {
        name: "everything before the reader's place counts as read",
        run: read_to_place,
    }
}

/// Late: the second reader has started the borrowed book (`inbox`), and holds an agent token only here.
pub(super) fn lent_scenario() -> Scenario {
    Scenario {
        name: "a borrowed book is read through the lender's access until the lender loses it",
        run: borrowed,
    }
}

/// The second reader, admitted earlier, whose library is the stand-in's Archive.
fn browser(cx: &Context<'_>) -> anyhow::Result<String> {
    cx.state
        .get("other")
        .context("the admission scenario admitted no second reader")
}

/// The second reader as themselves and as their TV, each with the path prefix their routes take.
fn both(cx: &Context<'_>) -> anyhow::Result<Vec<(String, &'static str)>> {
    let other = browser(cx)?;
    if cx.state.get("detail-tv").is_none() {
        pair_tv(cx, As::Cookie(&other), "detail-tv", "detail-tv-id")?;
    }
    let tv = cx.state.get("detail-tv").context("no TV paired")?;
    Ok(vec![(other, "/api/v2"), (tv, "/api/v2/display")])
}

/// The first reader's TV.
fn reader_tv(cx: &Context<'_>) -> anyhow::Result<String> {
    if cx.state.get("detail-reader-tv").is_none() {
        pair_tv(cx, cx.reader(), "detail-reader-tv", "detail-reader-tv-id")?;
    }
    cx.state.get("detail-reader-tv").context("no TV paired")
}

/// The books of the Archive's series `id`, in the series' order.
fn series(cx: &Context<'_>, id: &str) -> anyhow::Result<Vec<String>> {
    let other = browser(cx)?;
    let detail = cx
        .client
        .get(As::Cookie(&other), &format!("/api/v2/series/{id}"))?
        .expect(200)?;
    detail.json()?["books"]
        .as_array()
        .context("a series' books")?
        .iter()
        .map(|b| text(b, "id"))
        .collect()
}

/// `path` asked by nobody, with a forged cookie and with a well-formed one nobody holds.
fn signed_out(cx: &Context<'_>, method: &Method, path: &str) -> anyhow::Result<()> {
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
            &cx.client.send(method.clone(), who, path, None, &[])?,
            401,
            "sign_in_required",
        )?;
    }
    Ok(())
}

fn pages(cx: &Context<'_>) -> anyhow::Result<()> {
    let volumes = series(cx, "2")?;
    let lone = series(cx, "10")?;
    let other = browser(cx)?;
    for (cookie, base) in both(cx)? {
        let who = As::Cookie(&cookie);
        signed_out(cx, &Method::GET, &format!("{base}/books/{}/detail", volumes[0]))?;
        let page = cx
            .client
            .get(who, &format!("{base}/books/{}/detail", volumes[1]))?
            .expect(200)?;
        let page = page.json()?;
        ensure!(
            page["series"]["books"].as_array().is_some_and(|b| b.len() == 4) && page["about"].is_object(),
            "a volume's page names its series and what the library says: {page}"
        );
        let alone = cx
            .client
            .get(who, &format!("{base}/books/{}/detail", lone[0]))?
            .expect(200)?;
        ensure!(alone.json()?["series"].is_null(), "{}", alone.json()?);
        for id in [&volumes[0], &volumes[3]] {
            cx.client.get(who, &format!("{base}/books/{id}/detail"))?.expect(200)?;
        }
        for id in [MISSING, "1", "%01"] {
            refused(
                &cx.client.get(who, &format!("{base}/books/{id}/detail"))?,
                404,
                "book_not_found",
            )?;
        }
    }
    // The book as a shelf lists it.
    signed_out(cx, &Method::GET, &format!("/api/v2/books/{}", volumes[0]))?;
    for id in [&volumes[0], &volumes[2], &lone[0]] {
        cx.client
            .get(As::Cookie(&other), &format!("/api/v2/books/{id}"))?
            .expect(200)?;
    }
    refused(
        &cx.client.get(As::Cookie(&other), &format!("/api/v2/books/{MISSING}"))?,
        404,
        "book_not_found",
    )?;
    // The first reader's prepared book, with its sections and notes, and as their TV shows it.
    let mine = cx
        .client
        .get(cx.reader(), &format!("/api/v2/books/{}/detail", cx.book))?
        .expect(200)?;
    ensure!(
        mine.json()?["sections"].as_array().is_some_and(|s| !s.is_empty()),
        "the prepared book's sections: {}",
        mine.json()?
    );
    let tv = reader_tv(cx)?;
    let shown = cx
        .client
        .get(As::Cookie(&tv), &format!("/api/v2/display/books/{}/detail", cx.book))?
        .expect(200)?;
    ensure!(
        shown.json()?["book"]["coverPath"] == format!("display/covers/{}", cx.book),
        "{}",
        shown.json()?
    );
    Ok(())
}

/// The next issue's ID and the issues it skips.
fn next(cx: &Context<'_>, who: As<'_>, path: &str) -> anyhow::Result<(Option<String>, Value)> {
    let reply = cx.client.get(who, path)?.expect(200)?;
    let body = reply.json()?;
    Ok((body["book"]["id"].as_str().map(str::to_owned), body["skipped"].clone()))
}

fn next_issues(cx: &Context<'_>) -> anyhow::Result<()> {
    let volumes = series(cx, "2")?;
    let lone = series(cx, "10")?;
    for (cookie, base) in both(cx)? {
        let who = As::Cookie(&cookie);
        let path = |id: &str| format!("{base}/books/{id}/next-issue");
        signed_out(cx, &Method::GET, &path(&volumes[1]))?;
        let after = next(cx, who, &path(&volumes[1]))?;
        ensure!(
            after == (Some(volumes[2].clone()), json!([3])),
            "after volume 2 comes volume 4, skipping 3: {after:?}"
        );
        ensure!(next(cx, who, &path(&volumes[0]))? == (Some(volumes[1].clone()), json!([])));
        ensure!(next(cx, who, &path(&volumes[3]))? == (None, json!([])));
        // A book alone in its series, never prepared: no ComicInfo to go by.
        ensure!(next(cx, who, &path(&lone[0]))?.0.is_none());
        refused(&cx.client.get(who, &path(MISSING))?, 404, "book_not_found")?;
    }
    // A reader who hides missing volumes isn't told what reading on skips.
    let other = browser(cx)?;
    let preferences = "/api/v2/me/preferences";
    let hide = json!({"values": {"library.missingVolumes": "hide"}});
    send(cx, Method::PUT, As::Cookie(&other), preferences, &hide)?.expect(200)?;
    let hidden = next(
        cx,
        As::Cookie(&other),
        &format!("/api/v2/books/{}/next-issue", volumes[1]),
    );
    let show = json!({"values": {"library.missingVolumes": "show"}});
    send(cx, Method::PUT, As::Cookie(&other), preferences, &show)?.expect(200)?;
    ensure!(hidden? == (Some(volumes[2].clone()), json!([])));
    // The first reader's book is prepared, and isn't a comic.
    cx.client
        .get(cx.reader(), &format!("/api/v2/books/{}/next-issue", cx.book))?
        .expect(200)?;
    let tv = reader_tv(cx)?;
    cx.client
        .get(
            As::Cookie(&tv),
            &format!("/api/v2/display/books/{}/next-issue", cx.book),
        )?
        .expect(200)?;
    Ok(())
}

fn open(cx: &Context<'_>, tv: &str, book: &str, headers: &[(&str, &str)]) -> anyhow::Result<Reply> {
    cx.client.send(
        Method::POST,
        As::Cookie(tv),
        &format!("/api/v2/display/books/{book}/open"),
        Some(&json!({})),
        headers,
    )
}

fn opens(cx: &Context<'_>) -> anyhow::Result<()> {
    let tv = reader_tv(cx)?;
    let opened = open(cx, &tv, cx.book, &[])?.expect(200)?;
    let body = opened.json()?;
    ensure!(
        body["sections"].as_array().is_some_and(|s| !s.is_empty()) && body["text"].is_string(),
        "a TV opens the book in a section: {body}"
    );
    // Again, at the same place.
    open(cx, &tv, cx.book, &[])?.expect(200)?;
    refused(&open(cx, &tv, cx.book, &[ELSEWHERE])?, 403, "untrusted_origin")?;
    open(cx, &tv, cx.book, &[NO_ORIGIN])?;
    signed_out(cx, &Method::POST, &format!("/api/v2/display/books/{}/open", cx.book))?;
    refused(&open(cx, &tv, MISSING, &[])?, 404, "book_not_found")?;
    // A reader's own cookie opens nothing on a TV's route.
    refused(
        &cx.client.send(
            Method::POST,
            cx.reader(),
            &format!("/api/v2/display/books/{}/open", cx.book),
            Some(&json!({})),
            &[],
        )?,
        401,
        "sign_in_required",
    )?;
    // The Archive's books are the library's to give: Kavita has no file for them.
    let volumes = series(cx, "2")?;
    let (archive_tv, _) = both(cx)?.remove(1);
    open(cx, &archive_tv, &volumes[0], &[])?;
    Ok(())
}

fn read_to_place_refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    let volumes = series(cx, "2")?;
    for (cookie, base) in both(cx)? {
        let who = As::Cookie(&cookie);
        let path = format!("{base}/books/{}/read-to-place", volumes[0]);
        refused(
            &cx.client.send(Method::POST, who, &path, None, &[ELSEWHERE])?,
            403,
            "untrusted_origin",
        )?;
        signed_out(cx, &Method::POST, &path)?;
        // A book never prepared has no place to count up to.
        refused(
            &cx.client.send(Method::POST, who, &path, None, &[])?,
            409,
            "reading_place_required",
        )?;
        refused(
            &cx.client.send(
                Method::POST,
                who,
                &format!("{base}/books/{MISSING}/read-to-place"),
                None,
                &[],
            )?,
            404,
            "book_not_found",
        )?;
    }
    // The owner turns AI off for the reader: counting read is Intelligence's, refused before anything else.
    let other = browser(cx)?;
    let me = cx.client.get(As::Cookie(&other), "/api/v2/me")?.expect(200)?;
    let page = format!("/api/v2/admin/readers/{}/permissions", text(me.json()?, "id")?);
    let owner = cx.owner_cookie();
    let off = json!({"libraries": null, "download": true, "upload": true, "metadata": true, "intelligence": false,
        "dailyRequests": null, "monthlyRequests": null});
    cx.client.put(As::Cookie(&owner), &page, &off)?.expect(200)?;
    let mut denied = Vec::new();
    for (cookie, base) in both(cx)? {
        let path = format!("{base}/books/{}/read-to-place", volumes[0]);
        denied.push(
            cx.client
                .send(Method::POST, As::Cookie(&cookie), &path, None, &[ELSEWHERE]),
        );
    }
    cx.client.delete(As::Cookie(&owner), &page)?.expect(200)?;
    for reply in denied {
        refused(&reply?, 403, "permission_denied")?;
    }
    Ok(())
}

fn read_to_place(cx: &Context<'_>) -> anyhow::Result<()> {
    let tv = reader_tv(cx)?;
    for (who, base) in [(cx.reader(), "/api/v2"), (As::Cookie(&tv), "/api/v2/display")] {
        let path = format!("{base}/books/{}/read-to-place", cx.book);
        let reach = cx.client.send(Method::POST, who, &path, None, &[])?;
        ensure!(
            matches!(reach.status, 200 | 409),
            "counting read: {} {:?}",
            reach.status,
            reach.body
        );
    }
    Ok(())
}

/// The first reader lends their book: the borrower's shelf entry, page, next issue, search, TV and agent read it
/// through the lender's access. Once the owner hides every library from the lender, the next look ends the loan, and
/// nothing reads the book any more.
fn borrowed(cx: &Context<'_>) -> anyhow::Result<()> {
    let book = cx.book;
    let other = browser(cx)?;
    let them = As::Cookie(&other);
    let borrower = text(cx.client.get(them, "/api/v2/me")?.expect(200)?.json()?, "id")?;
    let lent = cx.client.post(
        cx.reader(),
        &format!("/api/v2/books/{book}/loans"),
        &json!({"borrower": borrower}),
    )?;
    if lent.status != 201 {
        return refused(&lent, 409, "borrower_has_book");
    }
    let loan = text(&lent.json()?["lent"][0], "id")?;
    for (cookie, base) in both(cx)? {
        let who = As::Cookie(&cookie);
        let page = cx
            .client
            .get(who, &format!("{base}/books/{book}/detail"))?
            .expect(200)?;
        ensure!(page.json()?["book"]["loan"]["id"] == loan.as_str(), "{}", page.json()?);
        cx.client
            .get(who, &format!("{base}/books/{book}/next-issue"))?
            .expect(200)?;
        cx.client.get(who, &format!("{base}/search?query=mara"))?.expect(200)?;
    }
    cx.client.get(them, &format!("/api/v2/books/{book}"))?.expect(200)?;
    let tv = cx.state.get("detail-tv").context("no TV paired")?;
    open(cx, &tv, book, &[])?.expect(200)?;
    cx.pace("agents", 8)?;
    let made = cx
        .client
        .post(them, "/api/v2/me/agents", &json!({"label": "Conformance borrower"}))?
        .expect(201)?;
    let secret = text(made.json()?, "secret")?;
    let token = text(&made.json()?["token"], "id")?;
    for tool in ["get_book", "get_reading_position"] {
        mcp::result(&mcp::call(cx, &secret, tool, &json!({"book_id": book}))?)?;
    }
    lender_loses(cx, &other, book)?;
    for (cookie, base) in both(cx)? {
        let who = As::Cookie(&cookie);
        refused(
            &cx.client.get(who, &format!("{base}/books/{book}/detail"))?,
            404,
            "book_not_found",
        )?;
    }
    refused(
        &cx.client.get(them, &format!("/api/v2/books/{book}"))?,
        404,
        "book_not_found",
    )?;
    refused(&open(cx, &tv, book, &[])?, 404, "book_not_found")?;
    mcp::failed(
        &mcp::call(cx, &secret, "get_book", &json!({"book_id": book}))?,
        "book_not_found",
    )?;
    cx.client
        .delete(them, &format!("/api/v2/me/agents/{token}"))?
        .expect(204)?;
    Ok(())
}

/// The owner hides every library from the lender: the borrower's next look at the book ends the loan.
fn lender_loses(cx: &Context<'_>, borrower: &str, book: &str) -> anyhow::Result<()> {
    let lender = text(cx.client.get(cx.reader(), "/api/v2/me")?.expect(200)?.json()?, "id")?;
    let page = format!("/api/v2/admin/readers/{lender}/permissions");
    let owner = cx.owner_cookie();
    let none = json!({"libraries": ["999"], "download": true, "upload": true, "metadata": true, "intelligence": true,
        "dailyRequests": null, "monthlyRequests": null});
    cx.client.put(As::Cookie(&owner), &page, &none)?.expect(200)?;
    let lost = cx.client.get(As::Cookie(borrower), &format!("/api/v2/books/{book}"));
    cx.client.delete(As::Cookie(&owner), &page)?.expect(200)?;
    refused(&lost?, 404, "book_not_found")
}
