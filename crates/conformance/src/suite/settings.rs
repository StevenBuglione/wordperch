mod feedback;
mod fonts;
mod marks;
mod shelves;

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::{Context, Scenario, cookie, refused, text};
use crate::client::{As, NO_ORIGIN, Payload, Reply};
use crate::json::Lookup as _;
use feedback::feedback;
use fonts::{adding_fonts, fonts};
use marks::marks;
use shelves::shelves;

const ME: &str = "/api/v2/me";
const TV: &str = "/api/v2/display/me";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a TV pairs to read the reader's account",
            run: pair,
        },
        Scenario {
            name: "settings follow the reader",
            run: preferences,
        },
        Scenario {
            name: "your data and what the AI read",
            run: data,
        },
        Scenario {
            name: "reading statistics and goals",
            run: statistics,
        },
        Scenario {
            name: "the reader's fonts",
            run: fonts,
        },
        Scenario {
            name: "adding fonts",
            run: adding_fonts,
        },
        Scenario {
            name: "collections and smart shelves",
            run: shelves,
        },
        Scenario {
            name: "marks, Up next and the Inbox",
            run: marks,
        },
        Scenario {
            name: "feedback reaches the owner",
            run: feedback,
        },
        Scenario {
            name: "the account's TV goes",
            run: unpair,
        },
    ]
}

fn tv(cx: &Context<'_>) -> anyhow::Result<String> {
    cx.state
        .get("account-tv")
        .context("no TV paired for the account scenarios")
}

fn pair(cx: &Context<'_>) -> anyhow::Result<()> {
    cx.pace("display-pairing", 4)?;
    let pending = cx
        .client
        .post(
            As::Nobody,
            "/api/v2/pairings",
            &json!({"name": "Den TV", "apiMajor": 2}),
        )?
        .expect(201)?;
    let body = pending.json()?;
    let (id, code, proof) = (text(body, "id")?, text(body, "code")?, text(body, "proof")?);
    cx.client
        .post(cx.reader(), "/api/v2/pairings/review", &json!({"code": code}))?
        .expect(200)?;
    cx.client
        .post(
            cx.reader(),
            &format!("/api/v2/pairings/{id}/approve"),
            &json!({"code": code}),
        )?
        .expect(204)?;
    let exchanged = cx
        .client
        .post(
            As::Nobody,
            &format!("/api/v2/pairings/{id}/exchange"),
            &json!({"proof": proof}),
        )?
        .expect(200)?;
    cx.state.set("account-tv", cookie(&exchanged, "wordperch-display")?);
    cx.state.set("account-tv-id", id);
    Ok(())
}

fn unpair(cx: &Context<'_>) -> anyhow::Result<()> {
    let id = cx.state.get("account-tv-id").context("no TV paired")?;
    cx.client
        .delete(cx.reader(), &format!("/api/v2/devices/{id}"))?
        .expect(204)?;
    refused(
        &cx.client.get(As::Cookie(&tv(cx)?), &format!("{TV}/preferences"))?,
        401,
        "sign_in_required",
    )
}

pub(super) fn body_refusals(
    cx: &Context<'_>,
    who: As<'_>,
    method: &Method,
    path: &str,
    maximum: usize,
    code: &str,
) -> anyhow::Result<()> {
    let valid = json!({});
    refused(
        &cx.client.send(method.clone(), who, path, Some(&valid), &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    refused(
        &cx.client
            .send_payload(method.clone(), who, path, Payload::Raw("text/plain", b"{}"), &[])?,
        415,
        "expected_json",
    )?;
    let long = format!("{{\"x\":\"{}\"}}", "a".repeat(maximum));
    refused(
        &cx.client.send_payload(
            method.clone(),
            who,
            path,
            Payload::Raw("application/json", long.as_bytes()),
            &[],
        )?,
        413,
        "request_too_large",
    )?;
    refused(
        &cx.client
            .send_payload(method.clone(), who, path, Payload::Raw("application/json", b"{"), &[])?,
        400,
        code,
    )
}

fn signed_out(cx: &Context<'_>, method: &Method, path: &str, body: Option<&Value>) -> anyhow::Result<()> {
    let display = path.starts_with(TV);
    let name = if display {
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
            &cx.client.send(method.clone(), who, path, body, &[])?,
            401,
            "sign_in_required",
        )?;
    }
    Ok(())
}

pub(super) fn send(cx: &Context<'_>, method: Method, who: As<'_>, path: &str, body: &Value) -> anyhow::Result<Reply> {
    cx.client.send(method, who, path, Some(body), &[])
}

fn preferences(cx: &Context<'_>) -> anyhow::Result<()> {
    let tv = tv(cx)?;
    for (who, base) in [(cx.reader(), ME), (As::Cookie(&tv), TV)] {
        let path = format!("{base}/preferences");
        signed_out(cx, &Method::GET, &path, None)?;
        let read = cx.client.get(who, &path)?.expect(200)?;
        ensure!(read.json()?.at("values").at("ask.keepDays") == "90", "{}", read.json()?);
        body_refusals(cx, who, &Method::PUT, &path, 8_000, "invalid_preferences")?;
        signed_out(
            cx,
            &Method::PUT,
            &path,
            Some(&json!({"values": {"notify.xray": "off"}})),
        )?;
        let too_many: serde_json::Map<String, Value> = (0..10).map(|i| (format!("k{i}"), json!("v"))).collect();
        for values in [
            json!({}),
            json!({"notify.unknown": "off"}),
            json!({"notify.xray": "loud"}),
            Value::Object(too_many),
        ] {
            refused(
                &send(cx, Method::PUT, who, &path, &json!({"values": values}))?,
                422,
                "invalid_preferences",
            )?;
        }
        let twice = br#"{"values":{"notify.quiet":"23-8","ask.keepDays":"30","notify.quiet":"off"}}"#;
        let changed = cx
            .client
            .send_payload(Method::PUT, who, &path, Payload::Raw("application/json", twice), &[])?
            .expect(200)?;
        ensure!(
            changed.json()?.at("values").at("notify.quiet") == "off",
            "{}",
            changed.json()?
        );
        send(
            cx,
            Method::PUT,
            who,
            &path,
            &json!({"values": {"notify.quiet": "22-7", "ask.keepDays": "90"}}),
        )?
        .expect(200)?;
    }
    Ok(())
}

fn data(cx: &Context<'_>) -> anyhow::Result<()> {
    let tv = tv(cx)?;
    for (who, base) in [(cx.reader(), ME), (As::Cookie(&tv), TV)] {
        for route in ["data", "ai-log"] {
            let path = format!("{base}/{route}");
            signed_out(cx, &Method::GET, &path, None)?;
            cx.client.get(who, &path)?.expect(200)?;
        }
    }
    Ok(())
}

fn statistics(cx: &Context<'_>) -> anyhow::Result<()> {
    let tv = tv(cx)?;
    for (who, base) in [(cx.reader(), ME), (As::Cookie(&tv), TV)] {
        let path = format!("{base}/stats");
        signed_out(cx, &Method::GET, &path, None)?;
        for zone in [
            "",
            "%2B02:00",
            "-0530",
            "%2B5",
            "UTC",
            "GMT",
            "UT%2B01:30",
            "GMT-00:00",
            "Z",
            "%2B19:00",
            "Mars/Olympus",
            "Europe/Paris",
            "America/New_York",
            "Asia/Kathmandu",
            "Pacific/Kiritimati",
            "SystemV/AST4",
            "EST5EDT",
            "EST",
            "europe/paris",
            "Europe/Paris%20",
            "+02:00",
            "x",
        ] {
            let stats = cx.client.get(who, &format!("{path}?zone={zone}"))?.expect(200)?;
            ensure!(stats.json()?.get("today").is_some(), "{}", stats.json()?);
        }
        cx.client.get(who, &path)?.expect(200)?;
    }
    let goals = format!("{ME}/stats/goals");
    body_refusals(cx, cx.reader(), &Method::PUT, &goals, 1_000, "invalid_goals")?;
    signed_out(cx, &Method::PUT, &goals, Some(&json!({"revision": 0})))?;
    let stats = cx.client.get(cx.reader(), &format!("{ME}/stats"))?.expect(200)?;
    let revision = stats
        .json()?
        .at("goals")
        .at("revision")
        .as_i64()
        .context("no goals revision")?;
    for invalid in [
        json!({"booksPerYear": 0}),
        json!({"minutesPerDay": 1441}),
        json!({"booksPerYear": 1001}),
    ] {
        let mut change = invalid;
        change.put("revision", json!(revision))?;
        refused(
            &send(cx, Method::PUT, cx.reader(), &goals, &change)?,
            422,
            "invalid_goals",
        )?;
    }
    refused(
        &send(
            cx,
            Method::PUT,
            cx.reader(),
            &goals,
            &json!({"booksPerYear": 12, "revision": revision + 5}),
        )?,
        409,
        "reading_goals_changed",
    )?;
    let set = send(
        cx,
        Method::PUT,
        cx.reader(),
        &goals,
        &json!({"booksPerYear": 12, "minutesPerDay": 30, "revision": revision}),
    )?
    .expect(200)?;
    ensure!(*set.json()?.at("revision") == json!(revision + 1), "{}", set.json()?);
    send(cx, Method::PUT, cx.reader(), &goals, &json!({"revision": revision + 1}))?.expect(200)?;
    Ok(())
}

pub(crate) fn next_second() {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    crate::clock::pause(std::time::Duration::from_nanos(
        1_000_000_000 - u64::from(now.subsec_nanos()) + 20_000_000,
    ));
}
