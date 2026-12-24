use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::annotations::pair_tv;
use super::settings::send;
use super::{Context, Scenario, mcp, refused, text};
use crate::client::{As, NO_ORIGIN, Reply};
use crate::json::Lookup as _;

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

pub(super) fn late_scenario() -> Scenario {
    Scenario {
        name: "everything before the reader's place counts as read",
        run: read_to_place,
    }
}

pub(super) fn lent_scenario() -> Scenario {
    Scenario {
        name: "a borrowed book is read through the lender's access until the lender loses it",
        run: borrowed,
    }
}

fn browser(cx: &Context<'_>) -> anyhow::Result<String> {
    cx.state
        .get("other")
        .context("the admission scenario admitted no second reader")
}

fn both(cx: &Context<'_>) -> anyhow::Result<Vec<(String, &'static str)>> {
    let other = browser(cx)?;
    if cx.state.get("detail-tv").is_none() {
        pair_tv(cx, As::Cookie(&other), "detail-tv", "detail-tv-id")?;
    }
    let tv = cx.state.get("detail-tv").context("no TV paired")?;
    Ok(vec![(other, "/api/v2"), (tv, "/api/v2/display")])
}

fn reader_tv(cx: &Context<'_>) -> anyhow::Result<String> {
    if cx.state.get("detail-reader-tv").is_none() {
        pair_tv(cx, cx.reader(), "detail-reader-tv", "detail-reader-tv-id")?;
    }
    cx.state.get("detail-reader-tv").context("no TV paired")
}

fn series(cx: &Context<'_>, id: &str) -> anyhow::Result<Vec<String>> {
    let other = browser(cx)?;
    let detail = cx
        .client
        .get(As::Cookie(&other), &format!("/api/v2/series/{id}"))?
        .expect(200)?;
    detail
        .json()?
        .at("books")
        .as_array()
        .context("a series' books")?
        .iter()
        .map(|b| text(b, "id"))
        .collect()
}

fn leading<const N: usize>(cx: &Context<'_>, id: &str) -> anyhow::Result<[String; N]> {
    let books = series(cx, id)?;
    let leading: &[String; N] = books
        .first_chunk()
        .with_context(|| format!("series {id} has {} books", books.len()))?;
    Ok(leading.clone())
}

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
    let [first, second, third, fourth] = leading(cx, "2")?;
    let [lone] = leading(cx, "10")?;
    let other = browser(cx)?;
    for (cookie, base) in both(cx)? {
        let who = As::Cookie(&cookie);
        signed_out(cx, &Method::GET, &format!("{base}/books/{first}/detail"))?;
        let page = cx
            .client
            .get(who, &format!("{base}/books/{second}/detail"))?
            .expect(200)?;
        let page = page.json()?;
        ensure!(
            page.at("series").at("books").as_array().is_some_and(|b| b.len() == 4) && page.at("about").is_object(),
            "a volume's page names its series and what the library says: {page}"
        );
        let alone = cx
            .client
            .get(who, &format!("{base}/books/{lone}/detail"))?
            .expect(200)?;
        ensure!(alone.json()?.at("series").is_null(), "{}", alone.json()?);
        for id in [&first, &fourth] {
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
    signed_out(cx, &Method::GET, &format!("/api/v2/books/{first}"))?;
    for id in [&first, &third, &lone] {
        cx.client
            .get(As::Cookie(&other), &format!("/api/v2/books/{id}"))?
            .expect(200)?;
    }
    refused(
        &cx.client.get(As::Cookie(&other), &format!("/api/v2/books/{MISSING}"))?,
        404,
        "book_not_found",
    )?;
    let mine = cx
        .client
        .get(cx.reader(), &format!("/api/v2/books/{}/detail", cx.book))?
        .expect(200)?;
    ensure!(
        mine.json()?.at("sections").as_array().is_some_and(|s| !s.is_empty()),
        "the prepared book's sections: {}",
        mine.json()?
    );
    named(mine.json()?)?;
    let tv = reader_tv(cx)?;
    let shown = cx
        .client
        .get(As::Cookie(&tv), &format!("/api/v2/display/books/{}/detail", cx.book))?
        .expect(200)?;
    ensure!(
        *shown.json()?.at("book").at("coverPath") == format!("display/covers/{}", cx.book),
        "{}",
        shown.json()?
    );
    Ok(())
}

fn next(cx: &Context<'_>, who: As<'_>, path: &str) -> anyhow::Result<(Option<String>, Value)> {
    let reply = cx.client.get(who, path)?.expect(200)?;
    let body = reply.json()?;
    Ok((
        body.at("book").at("id").as_str().map(str::to_owned),
        body.at("skipped").clone(),
    ))
}

fn next_issues(cx: &Context<'_>) -> anyhow::Result<()> {
    let [first, second, third, fourth] = leading(cx, "2")?;
    let [lone] = leading(cx, "10")?;
    for (cookie, base) in both(cx)? {
        let who = As::Cookie(&cookie);
        let path = |id: &str| format!("{base}/books/{id}/next-issue");
        signed_out(cx, &Method::GET, &path(&second))?;
        let after = next(cx, who, &path(&second))?;
        ensure!(
            after == (Some(third.clone()), json!([3])),
            "after volume 2 comes volume 4, skipping 3: {after:?}"
        );
        ensure!(next(cx, who, &path(&first))? == (Some(second.clone()), json!([])));
        ensure!(next(cx, who, &path(&fourth))? == (None, json!([])));
        ensure!(next(cx, who, &path(&lone))?.0.is_none());
        refused(&cx.client.get(who, &path(MISSING))?, 404, "book_not_found")?;
    }
    let other = browser(cx)?;
    let preferences = "/api/v2/me/preferences";
    let hide = json!({"values": {"library.missingVolumes": "hide"}});
    send(cx, Method::PUT, As::Cookie(&other), preferences, &hide)?.expect(200)?;
    let hidden = next(cx, As::Cookie(&other), &format!("/api/v2/books/{second}/next-issue"));
    let show = json!({"values": {"library.missingVolumes": "show"}});
    send(cx, Method::PUT, As::Cookie(&other), preferences, &show)?.expect(200)?;
    ensure!(hidden? == (Some(third.clone()), json!([])));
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

fn named(detail: &Value) -> anyhow::Result<()> {
    let sections = detail.at("sections").as_array().context("no sections")?;
    let contents = detail.at("contents").as_array().context("no table of contents")?;
    ensure!(
        sections.iter().any(|s| s.at("title").is_string()),
        "a section has the name its book gives it: {detail}"
    );
    ensure!(
        !contents.is_empty()
            && contents
                .iter()
                .all(|entry| sections.iter().any(|s| s.at("href") == entry.at("href"))),
        "every entry leads to a section: {detail}"
    );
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
        body.at("sections").as_array().is_some_and(|s| !s.is_empty()) && body.at("text").is_string(),
        "a TV opens the book in a section: {body}"
    );
    open(cx, &tv, cx.book, &[])?.expect(200)?;
    refused(&open(cx, &tv, cx.book, &[ELSEWHERE])?, 403, "untrusted_origin")?;
    open(cx, &tv, cx.book, &[NO_ORIGIN])?;
    signed_out(cx, &Method::POST, &format!("/api/v2/display/books/{}/open", cx.book))?;
    refused(&open(cx, &tv, MISSING, &[])?, 404, "book_not_found")?;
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
    let [first] = leading(cx, "2")?;
    let (archive_tv, _) = both(cx)?.remove(1);
    open(cx, &archive_tv, &first, &[])?;
    Ok(())
}

fn read_to_place_refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    let [first] = leading(cx, "2")?;
    for (cookie, base) in both(cx)? {
        let who = As::Cookie(&cookie);
        let path = format!("{base}/books/{first}/read-to-place");
        refused(
            &cx.client.send(Method::POST, who, &path, None, &[ELSEWHERE])?,
            403,
            "untrusted_origin",
        )?;
        signed_out(cx, &Method::POST, &path)?;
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
    let other = browser(cx)?;
    let me = cx.client.get(As::Cookie(&other), "/api/v2/me")?.expect(200)?;
    let page = format!("/api/v2/admin/readers/{}/permissions", text(me.json()?, "id")?);
    let owner = cx.owner_cookie();
    let off = json!({"libraries": null, "download": true, "upload": true, "metadata": true, "intelligence": false,
        "dailyRequests": null, "monthlyRequests": null});
    cx.client.put(As::Cookie(&owner), &page, &off)?.expect(200)?;
    let mut denied = Vec::new();
    for (cookie, base) in both(cx)? {
        let path = format!("{base}/books/{first}/read-to-place");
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
    let loan = text(lent.json()?.at("lent").at(0), "id")?;
    for (cookie, base) in both(cx)? {
        let who = As::Cookie(&cookie);
        let page = cx
            .client
            .get(who, &format!("{base}/books/{book}/detail"))?
            .expect(200)?;
        ensure!(
            page.json()?.at("book").at("loan").at("id") == loan.as_str(),
            "{}",
            page.json()?
        );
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
    let token = text(made.json()?.at("token"), "id")?;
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
