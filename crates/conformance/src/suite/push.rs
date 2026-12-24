use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::settings::{body_refusals, next_second, send};
use super::{Context, Scenario, nth, refused, text};
use crate::client::{As, NO_ORIGIN, Reply};
use crate::json::Lookup as _;
use crate::receivers::{self, DEVICE_AUTH, Received, Stand};

const ME: &str = "/api/v2/me";
const RELAY_TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "push devices register with their keys",
            run: registration,
        },
        Scenario {
            name: "a test alert reaches the push service and the relay",
            run: test_alerts,
        },
        Scenario {
            name: "the push round tells each device what is new",
            run: round,
        },
    ]
}

fn stand(cx: &Context<'_>) -> anyhow::Result<Option<Stand>> {
    cx.descriptor.receivers.as_ref().map(Stand::new).transpose()
}

fn device_path(id: &str) -> String {
    format!("{ME}/push/{id}")
}

fn web(stand: &Stand, path: &str, name: &str) -> anyhow::Result<Value> {
    Ok(json!({
        "name": name,
        "transport": "webpush",
        "endpoint": format!("{}{path}", stand.receivers.outside),
        "p256dh": receivers::b64(&receivers::device_public()?),
        "auth": receivers::b64(&DEVICE_AUTH),
        "form": "phone",
    }))
}

fn relay_device(name: &str) -> Value {
    json!({"name": name, "transport": "relay", "endpoint": RELAY_TOKEN, "form": "tablet", "utcOffsetMinutes": -300})
}

fn register(cx: &Context<'_>, id: &str, body: &Value) -> anyhow::Result<()> {
    send(cx, Method::PUT, cx.reader(), &device_path(id), body)?.expect(204)?;
    Ok(())
}

fn remove(cx: &Context<'_>, id: &str) -> anyhow::Result<()> {
    cx.client.delete(cx.reader(), &device_path(id))?.expect(204)?;
    Ok(())
}

fn alert(cx: &Context<'_>, id: &str) -> anyhow::Result<Reply> {
    cx.client
        .post(cx.reader(), &format!("{}/test", device_path(id)), &json!({}))
}

fn stored(cx: &Context<'_>, stand: &Stand) -> anyhow::Result<Value> {
    let db = rusqlite::Connection::open_with_flags(&cx.server.database, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut rows = db.prepare(
        "SELECT device_id, device_name, transport, endpoint, p256dh IS NOT NULL, form, utc_offset_minutes, failures,
                last_error, last_sent_at IS NOT NULL, pushed_through >= created_at FROM push_device ORDER BY device_id",
    )?;
    let devices = rows
        .query_map([], |r| {
            Ok(json!({
                "device": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "transport": r.get::<_, String>(2)?,
                "endpoint": r.get::<_, String>(3)?.replace(&stand.receivers.outside, "<outside>"),
                "keys": r.get::<_, bool>(4)?, "form": r.get::<_, String>(5)?, "offset": r.get::<_, i64>(6)?,
                "failures": r.get::<_, i64>(7)?, "lastError": r.get::<_, Option<String>>(8)?,
                "sent": r.get::<_, bool>(9)?, "throughStart": r.get::<_, bool>(10)?,
            }))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(Value::Array(devices))
}

fn observe_stored(cx: &Context<'_>, stand: &Stand, label: &str) -> anyhow::Result<()> {
    cx.client.observe(&format!("push_device: {label}"), stored(cx, stand)?);
    Ok(())
}

fn message_id(message: &Value) -> Value {
    let (Some(id), Some(at)) = (message.at("id").as_str(), message.at("at").as_i64()) else {
        return message.at("id").clone();
    };
    match id.rsplit_once('-') {
        Some((prefix @ ("test" | "inbox"), time)) if time == at.to_string() => json!(format!("{prefix}-<at>")),
        _ => json!(id),
    }
}

fn observe_push(cx: &Context<'_>, request: &Received, key: &str) -> anyhow::Result<Value> {
    let (rs, plain) = receivers::open(&request.body)?;
    let mut message: Value = serde_json::from_slice(&plain).context("the opened message isn't JSON")?;
    let id = text(&message, "id")?;
    message.put("id", message_id(&message))?;
    let authorization = request.header("authorization").context("no Authorization")?;
    let (signer, claims) = receivers::vapid(authorization)?;
    let expires = claims.at("exp").as_f64().unwrap_or_default() - request.at;
    let headers = |name: &str| request.header(name).map(str::to_owned);
    let seen = json!({
        "method": request.method, "path": request.path,
        "contentEncoding": headers("content-encoding"), "contentType": headers("content-type"),
        "ttl": headers("ttl"), "urgency": headers("urgency"),
        "topicOfMessage": request.header("topic") == Some(receivers::topic(&id).as_str()),
        "signedByServerKey": signer == key,
        "audience": claims.at("aud"), "subject": claims.at("sub"),
        "expiresInTwelveHours": (43_200.0 - expires).abs() < 120.0,
        "claims": claims.as_object().map(|c| c.keys().cloned().collect::<Vec<_>>()),
        "recordSize": rs, "length": request.body.len(), "message": message,
    });
    cx.client
        .observe(&format!("push service: {}", request.path), seen.clone());
    Ok(seen)
}

fn observe_relay(cx: &Context<'_>, stand: &Stand, request: &Received, ids: &[String]) -> anyhow::Result<()> {
    let body: Value = serde_json::from_slice(&request.body).context("the wake-up isn't JSON")?;
    let collapse = body.at("collapse").as_str().unwrap_or_default();
    let bearer = format!("Bearer {}", stand.receivers.relay_secret);
    cx.client.observe(
        &format!("relay: {}", request.path),
        json!({
            "method": request.method, "path": request.path,
            "authorization": request.header("authorization") == Some(bearer.as_str()),
            "contentType": request.header("content-type"),
            "keys": body.as_object().map(|b| b.keys().cloned().collect::<Vec<_>>()),
            "token": body.at("token"), "collapseIsTopic": ids.iter().any(|id| receivers::topic(id) == collapse),
        }),
    );
    Ok(())
}

fn server_key(cx: &Context<'_>) -> anyhow::Result<String> {
    let config = cx.client.get(cx.reader(), &format!("{ME}/push/config"))?.expect(200)?;
    text(config.json()?, "webPushKey")
}

fn registration(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(stand) = stand(cx)? else {
        return Ok(());
    };
    let config = format!("{ME}/push/config");
    refused(&cx.client.get(As::Nobody, &config)?, 401, "sign_in_required")?;
    let read = cx.client.get(cx.reader(), &config)?.expect(200)?;
    ensure!(read.json()?.at("relay") == true, "{}", read.json()?);
    let path = device_path("sign-up-1");
    body_refusals(cx, cx.reader(), &Method::PUT, &path, 4_000, "invalid_push_device")?;
    let good = web(&stand, "/push/sign-up-1", "  Reading\t phone ")?;
    endpoint_refusals(cx, &stand, &good)?;
    device_refusals(cx, &good)?;
    let mut loopback = good.clone();
    loopback.put("endpoint", json!("http://localhost:9/push"))?;
    refused(
        &send(cx, Method::PUT, cx.reader(), &path, &loopback)?,
        422,
        "invalid_push_endpoint",
    )?;
    refused(
        &send(cx, Method::PUT, As::Nobody, &path, &good)?,
        401,
        "sign_in_required",
    )?;
    let mut extra = good.clone();
    extra.put("kinds", json!("all"))?;
    refused(
        &send(cx, Method::PUT, cx.reader(), &path, &extra)?,
        400,
        "invalid_push_device",
    )?;
    register(cx, "sign-up-1", &good)?;
    register(cx, "sign-up-relay", &relay_device("Reading tablet"))?;
    let mut renamed = good.clone();
    renamed.put("name", json!("Phone \u{e9}t\u{e9}"))?;
    renamed.put("utcOffsetMinutes", json!(-840))?;
    register(cx, "sign-up-1", &renamed)?;
    observe_stored(cx, &stand, "registered")?;
    limit_and_removal(cx, &stand, &good)
}

fn endpoint_refusals(cx: &Context<'_>, stand: &Stand, good: &Value) -> anyhow::Result<()> {
    let outside = &stand.receivers.outside;
    let host = outside.trim_start_matches("http://");
    let long = format!("{outside}/{}", "x".repeat(1_000));
    for endpoint in [
        "ftp://push.example/x".to_owned(),
        format!("http://user@{host}/push"),
        format!("{outside}/push#fragment"),
        long,
        "push.example/x".into(),
        "http://127.0.0.1:9/push".into(),
        "http://localhost:9/push".into(),
        "http://169.254.169.254/latest".into(),
        "http://[::1]:9/push".into(),
        "http://[fe80::1]/push".into(),
        "http://0.0.0.0:9/push".into(),
        "http://224.0.0.1/push".into(),
    ] {
        let mut body = good.clone();
        body.put("endpoint", json!(endpoint))?;
        let reply = send(cx, Method::PUT, cx.reader(), &device_path("sign-up-1"), &body)?;
        refused(&reply, 422, "invalid_push_endpoint").with_context(|| endpoint.clone())?;
    }
    let mut both = good.clone();
    both.put("endpoint", json!("ftp://push.example/x"))?;
    refused(
        &send(cx, Method::PUT, cx.reader(), &device_path("short"), &both)?,
        422,
        "invalid_push_endpoint",
    )?;
    both.put("transport", json!("smoke"))?;
    refused(
        &send(cx, Method::PUT, cx.reader(), &device_path("sign-up-1"), &both)?,
        422,
        "invalid_push_endpoint",
    )?;
    Ok(())
}

fn device_refusals(cx: &Context<'_>, good: &Value) -> anyhow::Result<()> {
    let mut flipped = receivers::device_public()?;
    *flipped.get_mut(64).context("the device key is short")? ^= 1;
    let cases: Vec<(&str, &str, Value, &str)> = vec![
        ("short", "name", good.at("name").clone(), "invalid_push_device"),
        ("has.a.dot", "name", good.at("name").clone(), "invalid_push_device"),
        ("sign-up-1", "name", json!(" \t "), "invalid_push_device"),
        ("sign-up-1", "name", json!("n".repeat(61)), "invalid_push_device"),
        ("sign-up-1", "name", json!("Bell\u{7}"), "invalid_push_device"),
        ("sign-up-1", "form", json!("watch"), "invalid_push_device"),
        ("sign-up-1", "utcOffsetMinutes", json!(841), "invalid_push_device"),
        ("sign-up-1", "p256dh", Value::Null, "invalid_push_device"),
        (
            "sign-up-1",
            "p256dh",
            json!(receivers::b64(&flipped)),
            "invalid_push_device",
        ),
        (
            "sign-up-1",
            "auth",
            json!(receivers::b64(&DEVICE_AUTH[..15])),
            "invalid_push_device",
        ),
        ("sign-up-1", "auth", json!("!!not base64!!"), "invalid_push_device"),
        ("sign-up-1", "transport", json!("smoke"), "invalid_push_device"),
    ];
    for (id, field, value, code) in cases {
        let mut body = good.clone();
        body.put(field, value)?;
        let reply = send(cx, Method::PUT, cx.reader(), &device_path(id), &body)?;
        refused(&reply, 422, code).with_context(|| format!("{id} {field}"))?;
    }
    for token in ["abc", &RELAY_TOKEN.to_uppercase(), &"a".repeat(201)] {
        let mut body = relay_device("Tablet");
        body.put("endpoint", json!(token))?;
        let reply = send(cx, Method::PUT, cx.reader(), &device_path("sign-up-relay"), &body)?;
        refused(&reply, 422, "invalid_push_device")?;
    }
    Ok(())
}

fn limit_and_removal(cx: &Context<'_>, stand: &Stand, good: &Value) -> anyhow::Result<()> {
    let ids: Vec<String> = (0..18).map(|n| format!("limit-{n:02}")).collect();
    for id in &ids {
        register(cx, id, &web(stand, &format!("/push/{id}"), id)?)?;
    }
    let one_more = web(stand, "/push/limit-18", "One more")?;
    refused(
        &send(cx, Method::PUT, cx.reader(), &device_path("limit-18"), &one_more)?,
        429,
        "too_many_push_devices",
    )?;
    register(cx, "sign-up-1", good)?;
    let path = device_path("sign-up-1");
    refused(
        &cx.client.send(Method::DELETE, cx.reader(), &path, None, &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    refused(
        &cx.client.delete(cx.reader(), &device_path("x"))?,
        422,
        "invalid_push_device",
    )?;
    refused(&cx.client.delete(As::Nobody, &path)?, 401, "sign_in_required")?;
    refused(
        &cx.client.delete(cx.reader(), &device_path("short"))?,
        422,
        "invalid_push_device",
    )?;
    for id in ids
        .iter()
        .map(String::as_str)
        .chain(["sign-up-1", "sign-up-relay", "never-registered"])
    {
        remove(cx, id)?;
    }
    refused(&alert(cx, "sign-up-1")?, 404, "push_device_not_found")?;
    refused(
        &cx.client.post(As::Nobody, &format!("{path}/test"), &json!({}))?,
        401,
        "sign_in_required",
    )?;
    refused(
        &cx.client
            .send(Method::POST, cx.reader(), &format!("{path}/test"), None, &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    observe_stored(cx, stand, "removed")
}

fn test_alerts(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(stand) = stand(cx)? else {
        return Ok(());
    };
    stand.clear("/push/alert-")?;
    stand.clear("/relay/")?;
    let key = server_key(cx)?;
    register(cx, "alert-web", &web(&stand, "/push/alert-web", "Kitchen browser")?)?;
    register(cx, "alert-relay", &relay_device("Reading iPad"))?;
    let before = now();
    let sent = alert(cx, "alert-web")?.expect(200)?;
    ensure!(sent.json()?.at("sent") == true, "{}", sent.json()?);
    let pushed = stand.wait("/push/alert-web", 1, 10)?;
    observe_push(cx, nth(&pushed, 0)?, &key)?;
    alert(cx, "alert-relay")?.expect(200)?;
    let woken = stand.wait("/relay/", 1, 10)?;
    let ids: Vec<String> = (before - 1..=now() + 1).map(|t| format!("test-{t}")).collect();
    observe_relay(cx, &stand, nth(&woken, 0)?, &ids)?;
    observe_stored(cx, &stand, "alerted")?;
    stand.answer("/push/alert-web", 500, "  push\n\tservice   down ", 1)?;
    stand.answer("/relay/v1/wake", 503, "", 1)?;
    for id in ["alert-web", "alert-relay"] {
        let failed = alert(cx, id)?.expect(200)?;
        ensure!(failed.json()?.at("sent") == false, "{}", failed.json()?);
    }
    observe_stored(cx, &stand, "failed once")?;
    stand.answer("/push/alert-web", 400, &"x".repeat(200), 1)?;
    alert(cx, "alert-web")?.expect(200)?;
    observe_stored(cx, &stand, "refused")?;
    stand.answer("/push/alert-web", 410, "gone", 1)?;
    stand.answer("/relay/v1/wake", 410, "", 1)?;
    for id in ["alert-web", "alert-relay"] {
        alert(cx, id)?.expect(200)?;
        refused(&alert(cx, id)?, 404, "push_device_not_found")?;
    }
    register(cx, "alert-gone", &web(&stand, "/push/alert-gone", "Old laptop")?)?;
    stand.answer("/push/alert-gone", 404, "", 1)?;
    alert(cx, "alert-gone")?.expect(200)?;
    refused(&alert(cx, "alert-gone")?, 404, "push_device_not_found")?;
    observe_stored(cx, &stand, "ended")
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

fn answered_feedback(cx: &Context<'_>, count: usize) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    for n in 0..count {
        if n > 0 {
            next_second();
        }
        let body = json!({"kind": "idea", "body": format!("Push idea {n}")});
        let sent = cx
            .client
            .post(cx.reader(), &format!("{ME}/feedback"), &body)?
            .expect(201)?;
        let id = text(sent.json()?, "id")?;
        let read = json!({"state": "read"});
        send(
            cx,
            Method::PATCH,
            As::Cookie(&owner),
            &format!("/api/v2/admin/feedback/{id}"),
            &read,
        )?
        .expect(204)?;
    }
    Ok(())
}

fn preferences(cx: &Context<'_>, values: &Value) -> anyhow::Result<()> {
    let body = json!({ "values": values });
    send(cx, Method::PUT, cx.reader(), &format!("{ME}/preferences"), &body)?.expect(200)?;
    Ok(())
}

fn round(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(stand) = stand(cx)? else {
        return Ok(());
    };
    for prefix in ["/push/round-", "/relay/"] {
        stand.clear(prefix)?;
    }
    let key = server_key(cx)?;
    let earlier = cx.client.get(cx.reader(), &format!("{ME}/preferences"))?.expect(200)?;
    let earlier = earlier.json()?;
    let kept: Value = ["notify.admin", "notify.whileReading", "notify.quiet"]
        .iter()
        .map(|n| ((*n).to_owned(), earlier.at("values").at(n).clone()))
        .collect::<serde_json::Map<_, _>>()
        .into();
    preferences(
        cx,
        &json!({"notify.admin": "inbox", "notify.whileReading": "alert", "notify.quiet": "off"}),
    )?;
    stand.answer("/push/round-gone", 410, "Gone", 1)?;
    stand.answer("/push/round-refused", 413, "too big", 1)?;
    for id in ["round-count", "round-gone", "round-refused"] {
        register(cx, id, &web(&stand, &format!("/push/{id}"), id)?)?;
    }
    register(cx, "round-relay", &relay_device("Round iPad"))?;
    let count_id = first_wave(cx, &stand, &key)?;
    observe_relay(cx, &stand, nth(&stand.wait("/relay/", 1, 20)?, 0)?, &[count_id])?;
    settle();
    observe_stored(cx, &stand, "after the count")?;
    preferences(cx, &json!({"notify.admin": "inbox"}))?;
    next_second();
    answered_feedback(cx, 1)?;
    preferences(cx, &json!({"notify.admin": "every"}))?;
    let single = stand.wait("/push/round-count", 2, 20)?;
    let one = observe_push(cx, nth(&single, 1)?, &key)?;
    let one_id = text(one.at("message"), "id")?;
    observe_relay(cx, &stand, nth(&stand.wait("/relay/", 2, 20)?, 1)?, &[one_id])?;
    settle();
    observe_stored(cx, &stand, "after one more")?;
    for id in ["round-count", "round-gone", "round-refused", "round-relay"] {
        remove(cx, id)?;
    }
    preferences(cx, &kept)
}

fn first_wave(cx: &Context<'_>, stand: &Stand, key: &str) -> anyhow::Result<String> {
    next_second();
    answered_feedback(cx, 4)?;
    preferences(cx, &json!({"notify.admin": "every"}))?;
    let counted = stand.wait("/push/round-count", 1, 20)?;
    let count = observe_push(cx, nth(&counted, 0)?, key)?;
    observe_push(cx, nth(&stand.wait("/push/round-gone", 1, 20)?, 0)?, key)?;
    for request in stand
        .wait("/push/round-refused", 2, 20)?
        .get(..2)
        .context("two refused pushes")?
    {
        observe_push(cx, request, key)?;
    }
    Ok(format!("inbox-{}", count.at("message").at("at")))
}

fn settle() {
    crate::clock::pause(std::time::Duration::from_millis(1_000));
}
