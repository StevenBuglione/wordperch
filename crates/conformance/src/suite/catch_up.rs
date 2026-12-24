use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::json;

use super::annotations::{signed_out, untrusted};
use super::{Context, Scenario, refused};
use crate::json::Lookup as _;

const MISSING: &str = "00000000-0000-4000-8000-000000000000";
const OPERATION: &str = "5eedd385-0000-4000-8000-000000000001";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![Scenario {
        name: "a returning reader is caught up from what they read",
        run: caught_up,
    }]
}

fn caught_up(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = format!("/api/v2/books/{}/catch-up", cx.book);
    let shown = cx.client.get(cx.reader(), &path)?.expect(200)?;
    let page = shown.json()?;
    ensure!(page.at("told").is_null(), "nothing was written yet: {page}");
    ensure!(
        page.at("plain").at("highlights").is_array(),
        "the page without AI: {page}"
    );
    let ask = json!({"operationId": OPERATION});
    let asked = cx.client.post_stream(cx.reader(), &path, &ask, 20)?.expect(200)?;
    let lines = asked.json()?.at("lines").as_array().context("not a stream")?;
    ensure!(
        lines.len() == 1 && lines.iter().all(|line| line.at("state") == "none"),
        "no AI is connected: {lines:?}"
    );
    for (wrong, status) in [
        (json!({}), 400),
        (json!({"operationId": OPERATION, "place": 3}), 400),
        (json!({"operationId": "one"}), 422),
    ] {
        refused(
            &cx.client.post(cx.reader(), &path, &wrong)?,
            status,
            "invalid_question",
        )?;
    }
    let missing = format!("/api/v2/books/{MISSING}/catch-up");
    refused(&cx.client.get(cx.reader(), &missing)?, 404, "book_not_found")?;
    refused(&cx.client.post(cx.reader(), &missing, &ask)?, 404, "book_not_found")?;
    untrusted(cx, Method::POST, &path, Some(&ask))?;
    signed_out(cx, &Method::GET, &path, None)?;
    signed_out(cx, &Method::POST, &path, Some(&ask))?;
    Ok(())
}
