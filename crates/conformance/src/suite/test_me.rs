use anyhow::ensure;
use reqwest::Method;
use serde_json::json;

use super::annotations::{signed_out, untrusted};
use super::{Context, Scenario, refused};
use crate::json::Lookup as _;

const MISSING: &str = "00000000-0000-4000-8000-000000000000";
const OPERATION: &str = "5eedd385-0000-4000-8000-000000000002";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![Scenario {
        name: "a reader is asked about what they read, without AI",
        run: tested,
    }]
}

fn tested(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = format!("/api/v2/books/{}/test-me", cx.book);
    let words = format!("{path}/words");
    let shown = cx.client.get(cx.reader(), &path)?.expect(200)?;
    let round = shown.json()?;
    ensure!(round.at("round").is_string(), "a round has a name: {round}");
    ensure!(round.at("questions").is_array(), "and its questions: {round}");
    let answer = json!({"operationId": OPERATION, "round": "another", "question": "q1", "said": "Mara left."});
    let judged = cx.client.post_stream(cx.reader(), &words, &answer, 20)?.expect(200)?;
    let lines = judged.json()?;
    ensure!(
        lines.at("lines") == &json!([{"state": "none"}]),
        "a round that is over isn't judged: {lines}"
    );
    for (key, value, status) in [
        ("said", json!(" "), 422),
        ("operationId", json!("one"), 422),
        ("points", json!([]), 400),
    ] {
        let mut wrong = answer.clone();
        if let Some(wrong) = wrong.as_object_mut() {
            wrong.insert(key.to_owned(), value);
        }
        refused(
            &cx.client.post(cx.reader(), &words, &wrong)?,
            status,
            "invalid_question",
        )?;
    }
    let missing = format!("/api/v2/books/{MISSING}/test-me");
    refused(&cx.client.get(cx.reader(), &missing)?, 404, "book_not_found")?;
    refused(
        &cx.client.post(cx.reader(), &format!("{missing}/words"), &answer)?,
        404,
        "book_not_found",
    )?;
    untrusted(cx, Method::POST, &words, Some(&answer))?;
    signed_out(cx, &Method::GET, &path, None)?;
    signed_out(cx, &Method::POST, &words, Some(&answer))?;
    Ok(())
}
