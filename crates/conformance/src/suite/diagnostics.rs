use anyhow::ensure;
use reqwest::Method;
use serde_json::{Value, json};

use super::{Context, Scenario, refused};
use crate::client::As;
use crate::json::Lookup as _;

const MINE: &str = "/api/v2/me/diagnostics";
const REPORTS: &str = "/api/v2/me/diagnostics/reports";
const TV_REPORTS: &str = "/api/v2/display/me/diagnostics/reports";
const DEVELOPMENT: &str = "/api/v2/me/diagnostics/development";
const FILE: &str = "/api/v2/me/diagnostics/file";
const SERVER: &str = "/api/v2/admin/diagnostics";
const SERVER_FILE: &str = "/api/v2/admin/diagnostics/file";
const COLLECTOR: &str = "/api/v2/admin/diagnostics/collector";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a device reports to its own server",
            run: reports,
        },
        Scenario {
            name: "development mode goes on, off and away",
            run: development,
        },
        Scenario {
            name: "the owner sees, saves and deletes what was recorded",
            run: server,
        },
    ]
}

fn batch(id: &str) -> Value {
    json!({
        "batch": id,
        "app": { "platform": "android", "version": "2.0.0+204" },
        "entries": [{ "kind": "error", "at": 1_798_000_000_000_i64, "errorType": "StateError", "screen": "library" }],
    })
}

fn reports(cx: &Context<'_>) -> anyhow::Result<()> {
    let c = cx.client;
    let good = batch("conformance-1");
    refused(&c.post(As::Nobody, REPORTS, &good)?, 401, "sign_in_required")?;
    refused(&c.post(As::Nobody, TV_REPORTS, &good)?, 401, "sign_in_required")?;
    let elsewhere = [("Origin", "https://elsewhere.example")];
    let reply = c.send(Method::POST, cx.reader(), REPORTS, Some(&good), &elsewhere)?;
    refused(&reply, 403, "untrusted_origin")?;
    refused(
        &c.post_raw(cx.reader(), REPORTS, "text/plain", b"error")?,
        415,
        "expected_json",
    )?;
    let taken = c.post(cx.reader(), REPORTS, &good)?.expect(200)?;
    ensure!(taken.json()?.at("development") == &json!(false), "{:?}", taken.body);
    let mut wrong = batch("conformance-2");
    if let Some(entry) = wrong.pointer_mut("/entries/0") {
        *entry = json!({ "kind": "surprise", "at": 1 });
    }
    let reply = c.post(cx.reader(), REPORTS, &wrong)?;
    ensure!(reply.status == 400, "a made-up kind was taken: {}", reply.status);
    Ok(())
}

fn development(cx: &Context<'_>) -> anyhow::Result<()> {
    let c = cx.client;
    refused(&c.get(As::Nobody, MINE)?, 401, "sign_in_required")?;
    refused(&c.get(As::Nobody, FILE)?, 401, "sign_in_required")?;
    refused(
        &c.send(Method::PUT, As::Nobody, DEVELOPMENT, None, &[])?,
        401,
        "sign_in_required",
    )?;
    let off = c.get(cx.reader(), MINE)?.expect(200)?;
    ensure!(
        off.json()?.at("development").at("on") == &json!(false),
        "{:?}",
        off.body
    );
    let on = c.send(Method::PUT, cx.reader(), DEVELOPMENT, None, &[])?.expect(200)?;
    ensure!(on.json()?.at("development").at("on") == &json!(true), "{:?}", on.body);
    c.get(cx.reader(), &format!("/api/v2/books/{}", cx.book))?;
    let file = c.unrecorded()?.get(cx.reader(), FILE)?.expect(200)?;
    ensure!(file.raw.is_some_and(|(bytes, _)| bytes > 0), "the file is empty");
    let gone = c
        .delete(cx.reader(), &format!("{DEVELOPMENT}?delete=true"))?
        .expect(200)?;
    ensure!(
        gone.json()?.at("developmentRecords") == &json!(0),
        "something stayed behind: {:?}",
        gone.body
    );
    c.delete(cx.reader(), MINE)?.expect(204)?;
    Ok(())
}

fn server(cx: &Context<'_>) -> anyhow::Result<()> {
    let c = cx.client;
    for path in [SERVER, SERVER_FILE] {
        let reply = c.get(cx.reader(), path)?;
        ensure!(
            matches!(reply.status, 401 | 403),
            "a reader read {path}: {}",
            reply.status
        );
    }
    let owner = cx.owner_cookie();
    let owner = As::Cookie(&owner);
    let page = c.get(owner, SERVER)?.expect(200)?;
    ensure!(
        page.json()?.at("collector").is_null(),
        "a new server sends records away"
    );
    refused(
        &c.get(owner, &format!("{SERVER}/problems/0"))?,
        404,
        "problem_not_found",
    )?;
    let file = c.unrecorded()?.get(owner, SERVER_FILE)?.expect(200)?;
    ensure!(file.raw.is_some_and(|(bytes, _)| bytes > 0), "the file is empty");
    for (address, code) in [
        ("ftp://collector.example", "invalid_collector"),
        ("http://8.8.8.8:4318", "collector_needs_https"),
    ] {
        refused(&c.put(owner, COLLECTOR, &json!({ "address": address }))?, 400, code)?;
    }
    let set = json!({ "address": "http://127.0.0.1:9", "key": "conformance-collector" });
    let kept = c.put(owner, COLLECTOR, &set)?.expect(200)?;
    ensure!(
        !kept.json()?.to_string().contains("conformance-collector"),
        "the key came back"
    );
    let left = c.delete(owner, COLLECTOR)?.expect(200)?;
    ensure!(left.json()?.at("collector").is_null(), "the collector stayed");
    c.delete(owner, SERVER)?.expect(204)?;
    Ok(())
}
