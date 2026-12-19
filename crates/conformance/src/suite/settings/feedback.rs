use anyhow::ensure;
use reqwest::Method;
use serde_json::{Value, json};

use super::{ME, body_refusals, next_second, send};
use crate::client::{As, NO_ORIGIN};
use crate::json::Lookup as _;
use crate::suite::{Context, refused, text};

pub(super) fn feedback(cx: &Context<'_>) -> anyhow::Result<()> {
    next_second();
    let sent = |body: Value| -> anyhow::Result<String> {
        let reply = cx
            .client
            .post(cx.reader(), &format!("{ME}/feedback"), &body)?
            .expect(201)?;
        text(reply.json()?, "id")
    };
    let idea = sent(json!({"kind": "idea", "body": "A darker night mode"}))?;
    next_second();
    let report = sent(json!({"kind": "book", "body": "Chapter 2 is missing", "bookId": cx.book}))?;
    let owner = cx.owner_cookie();
    let list = "/api/v2/admin/feedback";
    for who in [As::Nobody, cx.reader()] {
        refused(&cx.client.get(who, list)?, 403, "owner_required")?;
    }
    let listed = cx.client.get(As::Cookie(&owner), list)?.expect(200)?;
    ensure!(
        listed.json()?.at("items").as_array().is_some_and(|i| i.len() >= 2),
        "{}",
        listed.json()?
    );
    let one = format!("{list}/{idea}");
    feedback_refusals(cx, &owner, &one, &idea)?;
    send(cx, Method::PATCH, As::Cookie(&owner), &one, &json!({"state": "read"}))?.expect(204)?;
    send(
        cx,
        Method::POST,
        As::Cookie(&owner),
        &format!("{one}/reply"),
        &json!({"body": " Coming soon. ", "upToChapter": 3}),
    )?
    .expect(204)?;
    send(
        cx,
        Method::POST,
        As::Cookie(&owner),
        &format!("{list}/{report}/reply"),
        &json!({"body": "Fixed it", "upToChapter": 2}),
    )?
    .expect(204)?;
    send(
        cx,
        Method::PATCH,
        As::Cookie(&owner),
        &format!("{list}/{report}"),
        &json!({"state": "done"}),
    )?
    .expect(204)?;
    cx.client.get(As::Cookie(&owner), list)?.expect(200)?;
    let inbox = cx.client.get(cx.reader(), &format!("{ME}/inbox"))?.expect(200)?;
    ensure!(
        inbox.json()?.to_string().contains("Your admin replied to your idea"),
        "{}",
        inbox.json()?
    );
    Ok(())
}

fn feedback_refusals(cx: &Context<'_>, owner: &str, one: &str, idea: &str) -> anyhow::Result<()> {
    for (method, path, body) in [
        (Method::PATCH, one.to_owned(), json!({"state": "done"})),
        (Method::POST, format!("{one}/reply"), json!({"body": "Thanks!"})),
    ] {
        let unknown = path.replace(idea, "00000000-0000-0000-0000-000000000000");
        let short = path.replace(idea, "short");
        refused(
            &cx.client
                .send(method.clone(), As::Cookie(owner), &path, Some(&body), &[NO_ORIGIN])?,
            403,
            "untrusted_origin",
        )?;
        refused(
            &cx.client.send(method.clone(), cx.reader(), &path, Some(&body), &[])?,
            403,
            "owner_required",
        )?;
        refused(
            &cx.client
                .send(method.clone(), As::Cookie(owner), &short, Some(&body), &[])?,
            404,
            "feedback_not_found",
        )?;
        body_refusals(cx, As::Cookie(owner), &method, &path, 2_048, "invalid_feedback")?;
        refused(
            &cx.client
                .send(method.clone(), As::Cookie(owner), &unknown, Some(&body), &[])?,
            404,
            "feedback_not_found",
        )?;
    }
    for state in ["", "archived"] {
        refused(
            &send(cx, Method::PATCH, As::Cookie(owner), one, &json!({"state": state}))?,
            422,
            "invalid_feedback",
        )?;
    }
    for reply in [
        json!({"body": "  "}),
        json!({"body": "x", "upToChapter": 0}),
        json!({"body": "y".repeat(2_000), "upToChapter": 1000}),
    ] {
        refused(
            &send(cx, Method::POST, As::Cookie(owner), &format!("{one}/reply"), &reply)?,
            422,
            "invalid_feedback",
        )?;
    }
    Ok(())
}
