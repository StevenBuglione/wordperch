use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::json;

use super::{FAR, MISSING, delete_note, note, signed_out, tv, untrusted};
use crate::client::{As, NO_ORIGIN, Reply};
use crate::json::Lookup as _;
use crate::suite::settings::{body_refusals, next_second, send};
use crate::suite::{Context, refused, text};

pub(super) fn highlights(cx: &Context<'_>) -> anyhow::Result<()> {
    let mut made = Vec::new();
    for (start, end, quote, body) in [
        (0, 26, "Mara left the old iron key", "Keys, keys #Iron and #sea"),
        (27, 50, "with Jory by the river.", ""),
        (51, 64, "Jory promised", "=SUM(1) \"quoted\", #promise"),
    ] {
        next_second();
        made.push(note(cx, start, end, quote, body)?);
    }
    let tv = tv(cx)?;
    for (who, path) in [
        (cx.reader(), "/api/v2/highlights"),
        (As::Cookie(&tv), "/api/v2/display/highlights"),
    ] {
        signed_out(cx, &Method::GET, path, None)?;
        for query in [
            "",
            "q=iron",
            "q=%23iron+key",
            "q=lantern",
            "tag=%23IRON",
            "tag=sea&q=keys",
            &format!("book={}", cx.book),
            "from=0&to=99999999999",
            "q=+++",
            "q=chapter+1",
        ] {
            cx.client.get(who, &format!("{path}?{query}"))?.expect(200)?;
        }
        for query in [
            "from=soon",
            "to=1.5",
            "from=5&to=5",
            "from=-1",
            &format!("q={}", "q".repeat(201)),
            &format!("tag={}", "t".repeat(41)),
            &format!("book={}", "b".repeat(65)),
            "cursor=nothing",
            "cursor=12.",
            &format!("cursor=1.{}", "x".repeat(96)),
        ] {
            refused(
                &cx.client.get(who, &format!("{path}?{query}"))?,
                422,
                "invalid_highlight_query",
            )?;
        }
        let first = cx.client.get(who, &format!("{path}?q=jory"))?.expect(200)?;
        let shown = first.json()?.at("highlights").as_array().context("no highlights")?;
        if let Some(last) = shown.first() {
            let id = text(last, "id")?;
            for at in [0, FAR] {
                cx.client
                    .get(who, &format!("{path}?q=jory&cursor={at}.{id}"))?
                    .expect(200)?;
            }
        }
    }
    exports(cx)?;
    for n in &made {
        delete_note(cx, &text(n, "id")?)?;
    }
    Ok(())
}

fn exports(cx: &Context<'_>) -> anyhow::Result<()> {
    let link = "/api/v2/highlights/export-link";
    body_refusals(cx, cx.reader(), &Method::POST, link, 2_000, "invalid_export")?;
    signed_out(cx, &Method::POST, link, Some(&json!({"format": "csv"})))?;
    for (invalid, status, code) in [
        (json!({"format": "pdf"}), 422, "invalid_export"),
        (
            json!({"format": "csv", "filter": {"from": 9, "to": 3}}),
            422,
            "invalid_highlight_query",
        ),
        (json!({"filter": {}}), 400, "invalid_export"),
    ] {
        refused(&send(cx, Method::POST, cx.reader(), link, &invalid)?, status, code)?;
    }
    for request in [
        json!({"format": "markdown"}),
        json!({"format": "markdown", "filter": {"q": "jory", "tag": "promise", "from": 0, "to": 99_999_999_999_i64}}),
        json!({"format": "csv", "filter": {"q": "nothing like this"}}),
    ] {
        let issued = send(cx, Method::POST, cx.reader(), link, &request)?.expect(200)?;
        let path = format!("/{}", text(issued.json()?, "path")?);
        cx.client.get(As::Nobody, &path)?.expect(200)?;
        refused(&cx.client.get(As::Nobody, &path)?, 401, "sign_in_required")?;
    }
    let export = "/api/v2/highlights/export";
    signed_out(cx, &Method::GET, export, None)?;
    refused(
        &cx.client
            .get(As::Nobody, &format!("{export}?ticket={}", "A".repeat(43)))?,
        401,
        "sign_in_required",
    )?;
    for query in [
        "",
        "format=markdown&tag=iron",
        "format=csv&q=nothing+like+this",
        "ticket=short",
    ] {
        let file = cx.client.get(cx.reader(), &format!("{export}?{query}"))?.expect(200)?;
        ensure!(
            file.headers.get("content-disposition").is_some(),
            "the export has no file name"
        );
    }
    for (query, code) in [
        ("format=pdf", "invalid_export"),
        ("from=soon", "invalid_highlight_query"),
        ("from=9&to=3", "invalid_highlight_query"),
    ] {
        refused(&cx.client.get(cx.reader(), &format!("{export}?{query}"))?, 422, code)?;
    }
    Ok(())
}

pub(super) fn bookmarks(cx: &Context<'_>) -> anyhow::Result<()> {
    let (_, href) = cx.chapter()?;
    let tv = tv(cx)?;
    let made = format!("/api/v2/books/{}/bookmarks", cx.book);
    for (n, (who, base)) in [
        (cx.reader(), "/api/v2/bookmarks"),
        (As::Cookie(&tv), "/api/v2/display/bookmarks"),
    ]
    .into_iter()
    .enumerate()
    {
        let mark = json!({"href": href, "offset": 3 + n, "excerpt": "The lantern"});
        let id = text(cx.client.post(cx.reader(), &made, &mark)?.expect(201)?.json()?, "id")?;
        let path = format!("{base}/{id}");
        refused(
            &cx.client.send(Method::DELETE, who, &path, None, &[NO_ORIGIN])?,
            403,
            "untrusted_origin",
        )?;
        signed_out(cx, &Method::DELETE, &path, None)?;
        if n == 1 {
            for who in [As::Nobody, As::Cookie("wordperch-display=forged")] {
                refused(
                    &cx.client.delete(who, &format!("{base}/short"))?,
                    401,
                    "sign_in_required",
                )?;
            }
        }
        refused(
            &cx.client.delete(who, &format!("{base}/short"))?,
            404,
            "bookmark_not_found",
        )?;
        refused(
            &cx.client.delete(who, &format!("{base}/{MISSING}"))?,
            404,
            "bookmark_not_found",
        )?;
        if let Some(other) = cx.state.get("other") {
            refused(
                &cx.client
                    .delete(As::Cookie(&other), &format!("/api/v2/bookmarks/{id}"))?,
                404,
                "bookmark_not_found",
            )?;
        }
        cx.client.delete(who, &path)?.expect(204)?;
        refused(&cx.client.delete(who, &path)?, 404, "bookmark_not_found")?;
    }
    drafts(cx, &tv, &href)
}

fn drafts(cx: &Context<'_>, tv: &str, href: &str) -> anyhow::Result<()> {
    let id = "00000000-0000-4000-8000-0000000000d1";
    cx.client
        .post(
            As::Cookie(tv),
            &format!("/api/v2/display/books/{}/note-drafts", cx.book),
            &json!({"id": id, "href": href, "start": 0, "end": 26, "quote": "Mara left the old iron key", "body": "Later"}),
        )?
        .expect(201)?;
    let path = format!("/api/v2/note-drafts/{id}");
    untrusted(cx, Method::DELETE, &path, None)?;
    signed_out(cx, &Method::DELETE, &path, None)?;
    refused(
        &cx.client.delete(cx.reader(), "/api/v2/note-drafts/short")?,
        404,
        "note_not_found",
    )?;
    if let Some(other) = cx.state.get("other") {
        cx.client.delete(As::Cookie(&other), &path)?.expect(204)?;
    }
    cx.client.delete(cx.reader(), &path)?.expect(204)?;
    cx.client.delete(cx.reader(), &path)?.expect(204)?;
    cx.client
        .delete(cx.reader(), &format!("/api/v2/note-drafts/{MISSING}"))?
        .expect(204)?;
    let left = cx.client.get(cx.reader(), "/api/v2/note-drafts")?.expect(200)?;
    ensure!(
        left.json()?.at("drafts").as_array().is_some_and(Vec::is_empty),
        "{}",
        left.json()?
    );
    Ok(())
}

pub(super) fn loans(cx: &Context<'_>) -> anyhow::Result<()> {
    for missing in ["short", MISSING] {
        let renew = format!("/api/v2/loans/{missing}/renew");
        refused(
            &cx.client.send(Method::POST, cx.reader(), &renew, None, &[])?,
            404,
            "loan_not_found",
        )?;
        refused(
            &cx.client.delete(cx.reader(), &format!("/api/v2/loans/{missing}"))?,
            404,
            "loan_not_found",
        )?;
    }
    let Some(other) = cx.state.get("other") else {
        return Ok(());
    };
    let borrower = text(
        cx.client.get(As::Cookie(&other), "/api/v2/me")?.expect(200)?.json()?,
        "id",
    )?;
    let path = format!("/api/v2/books/{}/loans", cx.book);
    let lent = cx.client.post(cx.reader(), &path, &json!({"borrower": borrower}))?;
    if lent.status != 201 {
        refused(&lent, 409, "borrower_has_book")?;
        return Ok(());
    }
    let loan = loan_id(&lent)?;
    let renew = format!("/api/v2/loans/{loan}/renew");
    let end = format!("/api/v2/loans/{loan}");
    untrusted(cx, Method::POST, &renew, None)?;
    signed_out(cx, &Method::POST, &renew, None)?;
    untrusted(cx, Method::DELETE, &end, None)?;
    signed_out(cx, &Method::DELETE, &end, None)?;
    refused(
        &cx.client.send(Method::POST, cx.reader(), &renew, None, &[])?,
        404,
        "loan_not_found",
    )?;
    cx.client
        .send(Method::POST, As::Cookie(&other), &renew, None, &[])?
        .expect(200)?;
    refused(
        &cx.client.send(Method::POST, As::Cookie(&other), &renew, None, &[])?,
        409,
        "loan_renewed",
    )?;
    cx.client.delete(As::Cookie(&other), &end)?.expect(204)?;
    refused(&cx.client.delete(As::Cookie(&other), &end)?, 404, "loan_not_found")?;
    let again = cx
        .client
        .post(cx.reader(), &path, &json!({"borrower": borrower}))?
        .expect(201)?;
    let recalled = format!("/api/v2/loans/{}", loan_id(&again)?);
    cx.client.delete(cx.reader(), &recalled)?.expect(204)?;
    refused(&cx.client.delete(cx.reader(), &recalled)?, 404, "loan_not_found")
}

fn loan_id(reply: &Reply) -> anyhow::Result<String> {
    let body = reply.json()?;
    body.at("lent")
        .as_array()
        .and_then(|l| l.first())
        .and_then(|l| l.at("id").as_str())
        .map(str::to_owned)
        .with_context(|| format!("no open loan in {body}"))
}
