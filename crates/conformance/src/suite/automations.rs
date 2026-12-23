use std::fmt::Write as _;
use std::path::Path;
use std::time::Duration;

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::settings::{body_refusals, next_second, send};
use super::{Context, Scenario, nth, refused, text};
use crate::client::{As, Reply};
use crate::json::Lookup as _;
use crate::receivers::{Received, Stand};

const AUTOMATIONS: &str = "/api/v2/me/automations";
const TOKEN: &str = "readwise-synthetic-token";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "readers add, change and test automations",
            run: setup,
        },
        Scenario {
            name: "automations send readers' events",
            run: delivery,
        },
    ]
}

fn stand(cx: &Context<'_>) -> anyhow::Result<Option<Stand>> {
    cx.descriptor.receivers.as_ref().map(Stand::new).transpose()
}

fn path(id: &str) -> String {
    format!("{AUTOMATIONS}/{id}")
}

fn create(cx: &Context<'_>, body: &Value) -> anyhow::Result<Reply> {
    send(cx, Method::POST, cx.reader(), AUTOMATIONS, body)
}

fn made(cx: &Context<'_>, body: &Value) -> anyhow::Result<(String, Option<String>)> {
    next_second();
    let reply = create(cx, body)?.expect(201)?;
    let json = reply.json()?;
    Ok((
        text(json.at("automation"), "id")?,
        json.at("secret").as_str().map(str::to_owned),
    ))
}

fn webhook(stand: &Stand, hook: &str, events: &[&str]) -> Value {
    json!({"target": "webhook", "label": "Book club", "events": events,
           "url": format!("{}/hook/{hook}", stand.receivers.outside)})
}

fn test(cx: &Context<'_>, id: &str) -> anyhow::Result<Value> {
    let reply = cx
        .client
        .post(cx.reader(), &format!("{}/test", path(id)), &json!({}))?
        .expect(200)?;
    Ok(reply.json()?.clone())
}

fn hmac_hex(secret: &str, timestamp: &str, body: &[u8]) -> String {
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, secret.as_bytes());
    let mut context = ring::hmac::Context::with_key(&key);
    context.update(timestamp.as_bytes());
    context.update(b".");
    context.update(body);
    context.sign().as_ref().iter().fold(String::new(), |mut hex, b| {
        let _ = write!(hex, "{b:02x}");
        hex
    })
}

fn observe_webhook(cx: &Context<'_>, request: &Received, secret: &str) -> anyhow::Result<Value> {
    let body: Value = serde_json::from_slice(&request.body).context("the webhook's body isn't JSON")?;
    let timestamp = request.header("x-wordperch-timestamp").unwrap_or_default();
    let signature = format!("sha256={}", hmac_hex(secret, timestamp, &request.body));
    let on_time = timestamp
        .parse::<u64>()
        .is_ok_and(|t| (Duration::from_secs(t).as_secs_f64() - request.at).abs() < 5.0);
    cx.client.observe(
        &format!("webhook: {}", request.path),
        json!({
            "method": request.method, "path": request.path,
            "contentType": request.header("content-type"), "userAgent": request.header("user-agent"),
            "event": request.header("x-wordperch-event"),
            "deliveryIsTheEventId": request.header("x-wordperch-delivery") == body.at("id").as_str(),
            "signed": request.header("x-wordperch-signature") == Some(signature.as_str()),
            "timestampIsNow": on_time, "body": body,
        }),
    );
    Ok(body)
}

fn observe_readwise(cx: &Context<'_>, request: &Received) -> anyhow::Result<()> {
    let body: Value = if request.body.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&request.body).context("Readwise's body isn't JSON")?
    };
    cx.client.observe(
        &format!("readwise: {}", request.path),
        json!({
            "method": request.method, "path": request.path,
            "authorization": request.header("authorization"), "contentType": request.header("content-type"),
            "body": body,
        }),
    );
    Ok(())
}

fn observe_exports(cx: &Context<'_>, label: &str) -> anyhow::Result<()> {
    let Some(root) = &cx.server.exports else {
        return Ok(());
    };
    let mut files = serde_json::Map::new();
    if root.exists() {
        walk(root, root, &mut files)?;
    }
    cx.client.observe(&format!("exports: {label}"), Value::Object(files));
    Ok(())
}

fn mask_updated(line: &str) -> String {
    if line.starts_with("updated: ") {
        "updated: <time>".into()
    } else {
        line.to_owned()
    }
}

fn walk(root: &Path, dir: &Path, files: &mut serde_json::Map<String, Value>) -> anyhow::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        let name = path.strip_prefix(root)?.to_string_lossy().into_owned();
        if path.is_dir() {
            files.insert(format!("{name}/"), Value::Null);
            walk(root, &path, files)?;
        } else {
            let text = std::fs::read_to_string(&path)?;
            let masked: Vec<String> = text.split('\n').map(mask_updated).collect();
            files.insert(name, Value::String(masked.join("\n")));
        }
    }
    Ok(())
}

fn refusals(cx: &Context<'_>, stand: &Stand) -> anyhow::Result<()> {
    refused(
        &send(cx, Method::POST, As::Nobody, AUTOMATIONS, &json!({}))?,
        401,
        "sign_in_required",
    )?;
    body_refusals(cx, cx.reader(), &Method::POST, AUTOMATIONS, 4_000, "invalid_automation")?;
    let good = webhook(stand, "refused", &["book.finished"]);
    let mut cases = Vec::new();
    for (key, value) in [
        ("target", json!("smoke")),
        ("label", json!("  ")),
        ("label", json!("x".repeat(61))),
        ("label", json!("a\u{85}b")),
        ("events", json!([])),
        ("events", json!(["book.lost"])),
        ("url", json!("ftp://hooks.example/x")),
        ("url", json!("https://user:pass@hooks.example/x")),
        ("url", json!("https://hooks.example/x#here")),
        ("url", json!("not a url")),
        ("url", Value::Null),
        ("plugin", json!("recorder")),
    ] {
        let mut body = good.clone();
        body.put(key, value)?;
        cases.push(body);
    }
    cases.push(json!({"target": "markdown", "label": "Up", "events": ["book.finished"], "folder": "../up"}));
    cases.push(json!({"target": "markdown", "label": "Hidden", "events": ["book.finished"], "folder": ".hidden"}));
    cases.push(json!({"target": "readwise", "label": "Rw", "events": ["book.finished"], "token": TOKEN}));
    cases.push(json!({"target": "readwise", "label": "Rw", "events": ["note.created"], "token": "  "}));
    cases.push(json!({"target": "readwise", "label": "Rw", "events": ["note.created"], "token": "a\u{1}b"}));
    cases.push(json!({"target": "hook", "label": "Hook", "events": ["book.finished"], "plugin": "x", "hook": "y"}));
    for body in &cases {
        refused(&create(cx, body)?, 422, "invalid_automation")?;
    }
    let unknown = path("00000000-0000-4000-8000-00000000a0a0");
    refused(
        &send(cx, Method::PATCH, cx.reader(), &unknown, &json!({"paused": true}))?,
        404,
        "automation_not_found",
    )?;
    refused(&cx.client.delete(cx.reader(), &unknown)?, 404, "automation_not_found")?;
    refused(
        &cx.client.get(cx.reader(), &format!("{unknown}/deliveries"))?,
        404,
        "automation_not_found",
    )?;
    let long = path(&"a".repeat(65));
    refused(
        &cx.client.post(cx.reader(), &format!("{long}/test"), &json!({}))?,
        404,
        "automation_not_found",
    )?;
    refused(
        &cx.client.post(cx.reader(), &format!("{long}/retry"), &json!({}))?,
        404,
        "automation_not_found",
    )?;
    refused(&cx.client.delete(cx.reader(), &long)?, 404, "automation_not_found")?;
    body_refusals(cx, cx.reader(), &Method::PATCH, &unknown, 1_000, "invalid_automation")
}

fn setup(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(stand) = stand(cx)? else {
        return Ok(());
    };
    stand.clear("/hook/")?;
    stand.clear("/api/v2/")?;
    refusals(cx, &stand)?;
    let (hook, secret) = made(cx, &webhook(&stand, "settings", &["note.created", "book.finished"]))?;
    let secret = secret.context("a webhook's secret")?;
    let (folder, _) = made(
        cx,
        &json!({"target": "markdown", "label": "Vault", "events": ["highlight.created"], "folder": " Reading notes "}),
    )?;
    let (readwise, none) = made(
        cx,
        &json!({"target": "readwise", "label": "Readwise", "events": ["note.created", "highlight.created"], "token": format!(" {TOKEN} ")}),
    )?;
    ensure!(none.is_none(), "a Readwise token came back");
    test(cx, &hook)?;
    observe_webhook(cx, nth(&stand.wait("/hook/settings", 1, 20)?, 0)?, &secret)?;
    test(cx, &readwise)?;
    observe_readwise(cx, nth(&stand.wait("/api/v2/auth/", 1, 20)?, 0)?)?;
    test(cx, &folder)?;
    observe_exports(cx, "after the test")?;
    stand.answer("/hook/settings", 500, "", 1)?;
    test(cx, &hook)?;
    stand.answer("/hook/settings", 410, "", 1)?;
    test(cx, &hook)?;
    stand.answer("/api/v2/auth/", 401, "", 1)?;
    test(cx, &readwise)?;
    let (inside, _) = made(
        cx,
        &json!({"target": "webhook", "label": "Inside", "events": ["book.finished"],
                                       "url": "http://127.0.0.1:9/hook"}),
    )?;
    test(cx, &inside)?;
    changes(cx, &hook)?;
    limit(cx)?;
    for id in [&hook, &folder, &readwise, &inside] {
        cx.client.delete(cx.reader(), &path(id))?.expect(204)?;
    }
    refused(
        &cx.client.delete(cx.reader(), &path(&hook))?,
        404,
        "automation_not_found",
    )?;
    cx.client.get(cx.reader(), AUTOMATIONS)?.expect(200)?;
    Ok(())
}

fn changes(cx: &Context<'_>, id: &str) -> anyhow::Result<()> {
    let at = path(id);
    for change in [
        json!({"label": "  Club  "}),
        json!({"paused": true}),
        json!({"events": ["book.finished", "highlight.created", "book.finished"]}),
        json!({"paused": false, "events": ["note.created"]}),
    ] {
        send(cx, Method::PATCH, cx.reader(), &at, &change)?.expect(200)?;
    }
    for change in [json!({"label": ""}), json!({"events": []}), json!({"events": ["nope"]})] {
        refused(
            &send(cx, Method::PATCH, cx.reader(), &at, &change)?,
            422,
            "invalid_automation",
        )?;
    }
    cx.client.get(cx.reader(), &format!("{at}/deliveries"))?.expect(200)?;
    cx.client
        .post(cx.reader(), &format!("{at}/retry"), &json!({}))?
        .expect(200)?;
    cx.client.get(cx.reader(), AUTOMATIONS)?.expect(200)?;
    Ok(())
}

fn limit(cx: &Context<'_>) -> anyhow::Result<()> {
    let listed = cx.client.get(cx.reader(), AUTOMATIONS)?.expect(200)?;
    let have = listed.json()?.at("automations").as_array().map_or(0, Vec::len);
    let mut extra = Vec::new();
    for n in have..20 {
        let body =
            json!({"target": "markdown", "label": format!("Shelf {n}"), "events": ["book.added"], "folder": "Shelf"});
        let reply = create(cx, &body)?.expect(201)?;
        extra.push(text(reply.json()?.at("automation"), "id")?);
    }
    let one_more = json!({"target": "markdown", "label": "One more", "events": ["book.added"], "folder": "Shelf"});
    refused(&create(cx, &one_more)?, 429, "automation_limit")?;
    for id in extra {
        cx.client.delete(cx.reader(), &path(&id))?.expect(204)?;
    }
    Ok(())
}

fn delivery(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(stand) = stand(cx)? else {
        return Ok(());
    };
    stand.clear("/hook/")?;
    stand.clear("/api/v2/")?;
    let both = ["highlight.created", "note.created"];
    stand.answer("/hook/round", 404, "", 1)?;
    let (hook, secret) = made(
        cx,
        &webhook(&stand, "round", &["highlight.created", "note.created", "book.finished"]),
    )?;
    let secret = secret.context("a webhook's secret")?;
    let (readwise, _) = made(
        cx,
        &json!({"target": "readwise", "label": "Readwise", "events": both, "token": TOKEN}),
    )?;
    let (folder, _) = made(
        cx,
        &json!({"target": "markdown", "label": "Vault", "events": both, "folder": "Books"}),
    )?;
    let (_, href) = cx.chapter()?;
    let notes = format!("/api/v2/books/{}/notes", cx.book);
    let mut kept = Vec::new();
    for (n, body) in ["Mine, about the key.", ""].iter().enumerate() {
        let note = json!({"href": href, "start": n * 5, "end": n * 5 + 4, "quote": "Mara left", "body": body});
        let reply = send(cx, Method::POST, cx.reader(), &notes, &note)?.expect(201)?;
        kept.push(text(reply.json()?, "id")?);
    }
    let refused_once = stand.wait("/hook/round", 2, 30)?;
    observe_webhook(cx, nth(&refused_once, 0)?, &secret)?;
    observe_webhook(cx, nth(&refused_once, 1)?, &secret)?;
    for request in stand.wait("/api/v2/highlights/", 2, 30)? {
        observe_readwise(cx, &request)?;
    }
    for id in [&hook, &readwise, &folder] {
        delivered(cx, id)?;
    }
    observe_exports(cx, "after the round")?;
    for id in [&hook, &readwise, &folder] {
        cx.client
            .get(cx.reader(), &format!("{}/deliveries", path(id)))?
            .expect(200)?;
    }
    cx.client
        .post(cx.reader(), &format!("{}/retry", path(&hook)), &json!({}))?
        .expect(200)?;
    observe_webhook(cx, nth(&stand.wait("/hook/round", 3, 30)?, 2)?, &secret)?;
    delivered(cx, &hook)?;
    cx.client
        .get(cx.reader(), &format!("{}/deliveries", path(&hook)))?
        .expect(200)?;
    cx.client.get(cx.reader(), AUTOMATIONS)?.expect(200)?;
    for id in [&hook, &readwise, &folder] {
        cx.client.delete(cx.reader(), &path(id))?.expect(204)?;
    }
    for note in kept {
        cx.client
            .delete(cx.reader(), &format!("/api/v2/notes/{note}"))?
            .expect(204)?;
    }
    Ok(())
}

fn delivered(cx: &Context<'_>, id: &str) -> anyhow::Result<()> {
    cx.client
        .wait_for(cx.reader(), &format!("{}/deliveries", path(id)), 30, |reply| {
            reply.json().is_ok_and(|json| {
                json.at("deliveries").as_array().is_some_and(|all| {
                    all.len() >= 2 && all.iter().all(|delivery| !delivery.at("finishedAt").is_null())
                })
            })
        })
}
