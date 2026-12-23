use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::annotations::pair_tv;
use super::settings::{next_second, send};
use super::{Context, Scenario, nth, refused, text};
use crate::client::As;
use crate::json::Lookup as _;

const ME: &str = "/api/v2/me";
const TV: &str = "/api/v2/display/me";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "the Inbox gathers answers and drafts",
            run: answers_and_drafts,
        },
        Scenario {
            name: "the Inbox names only what the reader may open",
            run: news_and_loans,
        },
    ]
}

fn inbox(cx: &Context<'_>, who: As<'_>, base: &str) -> anyhow::Result<Value> {
    Ok(cx
        .client
        .get(who, &format!("{base}/inbox"))?
        .expect(200)?
        .json()?
        .clone())
}

fn of_kind<'v>(inbox: &'v Value, kind: &str) -> Vec<&'v Value> {
    inbox
        .at("items")
        .as_array()
        .into_iter()
        .flatten()
        .filter(|i| i.at("kind") == kind)
        .collect()
}

fn about_reports(inbox: &Value) -> usize {
    of_kind(inbox, "admin")
        .into_iter()
        .filter(|item| item.at("id").as_str().is_some_and(|id| id.starts_with("admin-")))
        .count()
}

fn notify(cx: &Context<'_>, who: As<'_>, name: &str, value: &str) -> anyhow::Result<()> {
    send(
        cx,
        Method::PUT,
        who,
        &format!("{ME}/preferences"),
        &json!({"values": {name: value}}),
    )?
    .expect(200)?;
    Ok(())
}

fn signed_out(cx: &Context<'_>) -> anyhow::Result<()> {
    for (base, name) in [(ME, "wordperch-reader"), (TV, "wordperch-display")] {
        for who in [
            As::Nobody,
            As::Cookie(&format!("{name}=forged")),
            As::Cookie(&format!("{name}=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA")),
        ] {
            refused(&cx.client.get(who, &format!("{base}/inbox"))?, 401, "sign_in_required")?;
        }
    }
    Ok(())
}

fn feedback(cx: &Context<'_>, who: As<'_>, body: &Value) -> anyhow::Result<String> {
    let sent = cx.client.post(who, &format!("{ME}/feedback"), body)?.expect(201)?;
    text(sent.json()?, "id")
}

fn answers_and_drafts(cx: &Context<'_>) -> anyhow::Result<()> {
    signed_out(cx)?;
    pair_tv(cx, cx.reader(), "inbox-tv", "inbox-tv-id")?;
    let tv = cx.state.get("inbox-tv").context("no TV paired for the Inbox")?;
    let owner = cx.owner_cookie();
    let admin = "/api/v2/admin/feedback";
    next_second();
    let idea = feedback(cx, cx.reader(), &json!({"kind": "idea", "body": "A quieter page turn"}))?;
    let long = format!("{}\u{1F600} and more", "x".repeat(119));
    let problem = feedback(cx, cx.reader(), &json!({"kind": "problem", "body": long}))?;
    send(
        cx,
        Method::PATCH,
        As::Cookie(&owner),
        &format!("{admin}/{idea}"),
        &json!({"state": "read"}),
    )?
    .expect(204)?;
    next_second();
    send(
        cx,
        Method::PATCH,
        As::Cookie(&owner),
        &format!("{admin}/{problem}"),
        &json!({"state": "done"}),
    )?
    .expect(204)?;
    let (_, href) = cx.chapter()?;
    let drafts = format!("/api/v2/display/books/{}/note-drafts", cx.book);
    let mut made = Vec::new();
    for (n, body) in [String::new(), "Jory's promise ".repeat(12)].into_iter().enumerate() {
        next_second();
        let id = format!("00000000-0000-4000-8000-0000000000e{n}");
        let draft =
            json!({"id": id, "href": href, "start": 0, "end": 26, "quote": "Mara left the old iron key", "body": body});
        cx.client.post(As::Cookie(&tv), &drafts, &draft)?.expect(201)?;
        made.push(id);
    }
    next_second();
    for (who, base) in [(cx.reader(), ME), (As::Cookie(&tv), TV)] {
        let read = inbox(cx, who, base)?;
        ensure!(about_reports(&read) == 2, "{read}");
        ensure!(of_kind(&read, "draft").len() == 2, "{read}");
    }
    notify(cx, cx.reader(), "notify.admin", "off")?;
    let quiet = inbox(cx, cx.reader(), ME)?;
    ensure!(
        about_reports(&quiet) == 0 && of_kind(&quiet, "reply").is_empty(),
        "{quiet}"
    );
    ensure!(
        cx.state.get("other").is_none() || !of_kind(&quiet, "loan").is_empty(),
        "a loan note went with the admin's news: {quiet}"
    );
    notify(cx, cx.reader(), "notify.admin", "inbox")?;
    cx.client
        .send(Method::POST, cx.reader(), &format!("{ME}/inbox/seen"), None, &[])?
        .expect(204)?;
    let seen = inbox(cx, As::Cookie(&tv), TV)?;
    ensure!(seen.at("unread") == 0, "{seen}");
    for id in made {
        cx.client
            .delete(cx.reader(), &format!("/api/v2/note-drafts/{id}"))?
            .expect(204)?;
    }
    let id = cx.state.get("inbox-tv-id").context("no TV paired")?;
    cx.client
        .delete(cx.reader(), &format!("/api/v2/devices/{id}"))?
        .expect(204)?;
    Ok(())
}

fn news_and_loans(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(other) = cx.state.get("other") else {
        return Ok(());
    };
    let them = As::Cookie(&other);
    let news = inbox(cx, them, ME)?;
    ensure!(of_kind(&news, "books").len() == 1, "{news}");
    ensure!(of_kind(&news, "book").len() == 2, "{news}");
    notify(cx, them, "notify.newBooks", "off")?;
    let quiet = inbox(cx, them, ME)?;
    ensure!(
        of_kind(&quiet, "books").is_empty() && of_kind(&quiet, "book").is_empty(),
        "{quiet}"
    );
    notify(cx, them, "notify.newBooks", "inbox")?;
    ensure!(
        of_kind(&inbox(cx, cx.reader(), ME)?, "book").is_empty(),
        "the Archive's news reached the lender"
    );
    next_second();
    let borrower = text(cx.client.get(them, ME)?.expect(200)?.json()?, "id")?;
    let loans = format!("/api/v2/books/{}/loans", cx.book);
    let lent = cx.client.post(cx.reader(), &loans, &json!({"borrower": borrower}))?;
    if lent.status != 201 {
        return refused(&lent, 409, "borrower_has_book");
    }
    let loan = lent
        .json()?
        .at("lent")
        .at(0)
        .at("id")
        .as_str()
        .context("no open loan")?
        .to_owned();
    next_second();
    let report = feedback(
        cx,
        them,
        &json!({"kind": "book", "body": "The map is blurry", "bookId": cx.book}),
    )?;
    send(
        cx,
        Method::POST,
        As::Cookie(&cx.owner_cookie()),
        &format!("/api/v2/admin/feedback/{report}/reply"),
        &json!({"body": "Fixed in the new file", "upToChapter": 1}),
    )?
    .expect(204)?;
    next_second();
    held(cx, them, &borrower)?;
    next_second();
    cx.client
        .delete(cx.reader(), &format!("/api/v2/loans/{loan}"))?
        .expect(204)?;
    next_second();
    let after = inbox(cx, them, ME)?;
    ensure!(
        of_kind(&after, "reply").is_empty(),
        "the reply outlived the loan: {after}"
    );
    ensure!(
        of_kind(&after, "loan").iter().all(|l| l.at("bookId").is_null()),
        "a loan note still opens the book: {after}"
    );
    Ok(())
}

fn held(cx: &Context<'_>, them: As<'_>, borrower: &str) -> anyhow::Result<()> {
    let waiting = |words: &str| -> anyhow::Result<()> {
        let read = inbox(cx, them, ME)?;
        let reply = of_kind(&read, "reply");
        ensure!(
            reply.len() == 1
                && nth(&reply, 0)?.at("waitsFor") == 1
                && nth(&reply, 0)?
                    .at("body")
                    .as_str()
                    .is_some_and(|b| b.starts_with(words)),
            "{read}"
        );
        Ok(())
    };
    waiting("It talks about")?;
    let prepared = cx
        .client
        .send(
            Method::POST,
            them,
            &format!("/api/v2/books/{}/prepare", cx.book),
            None,
            &[],
        )?
        .expect(200)?;
    let edition = text(prepared.json()?, "editionId")?;
    let manifest = cx
        .client
        .get(them, &format!("/api/v2/editions/{edition}/manifest"))?
        .expect(200)?;
    let href = manifest
        .json()?
        .at("blocks")
        .at(0)
        .at("href")
        .as_str()
        .context("the manifest has no block")?
        .to_owned();
    cx.client
        .send(
            Method::PUT,
            them,
            &format!("/api/v2/editions/{edition}/progress"),
            Some(&json!({"href": href, "offset": 20})),
            &[
                ("If-None-Match", "*"),
                ("Idempotency-Key", "inbox-borrower-place-0001"),
                ("WordPerch-Reader", borrower),
            ],
        )?
        .expect(200)?;
    waiting("Your place is past Chapter 1")?;
    cx.client
        .send(
            Method::POST,
            them,
            &format!("/api/v2/books/{}/read-to-place", cx.book),
            None,
            &[],
        )?
        .expect(200)?;
    let opened = inbox(cx, them, ME)?;
    let reply = of_kind(&opened, "reply");
    ensure!(
        reply.len() == 1
            && nth(&reply, 0)?.at("waitsFor").is_null()
            && nth(&reply, 0)?.at("body") == "Fixed in the new file",
        "{opened}"
    );
    Ok(())
}
