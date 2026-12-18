//! What the server keeps for a reader on every device: settings, Your data, statistics and goals, fonts,
//! collections and smart shelves, marks and Up next, the Inbox's seen mark, the AI's read log, and the owner's view
//! of feedback. Each route is asked as the reader and, where it has one, as a paired TV; each refusal is asked in
//! the order the server checks.
//!
//! A TV is paired once for these scenarios and removed by the last of them.

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::{Context, Scenario, cookie, refused, text};
use crate::client::{As, NO_ORIGIN, Payload, Reply};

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

/// The paired TV's cookie, or the reader's when no TV could pair, so later scenarios still run.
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

/// A write's refusals before its body is read: a page from elsewhere, a body that isn't JSON or is too long, and
/// JSON that doesn't parse.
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

/// Who may read: nobody signed in, a forged cookie, a well-formed one nobody issued.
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
        ensure!(read.json()?["values"]["ask.keepDays"] == "90", "{}", read.json()?);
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
        // A changed keep limit prunes the reader's Ask history at once. A setting named twice keeps its last value.
        let twice = br#"{"values":{"notify.quiet":"23-8","ask.keepDays":"30","notify.quiet":"off"}}"#;
        let changed = cx
            .client
            .send_payload(Method::PUT, who, &path, Payload::Raw("application/json", twice), &[])?
            .expect(200)?;
        ensure!(
            changed.json()?["values"]["notify.quiet"] == "off",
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
        // Fixed offsets in each form `ZoneId.of` reads, then names it doesn't, then regions: half-hour and 14-hour
        // offsets, the JDK's own `SystemV` and linked names, and names the JDK refuses.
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
    let revision = stats.json()?["goals"]["revision"]
        .as_i64()
        .context("no goals revision")?;
    for invalid in [
        json!({"booksPerYear": 0}),
        json!({"minutesPerDay": 1441}),
        json!({"booksPerYear": 1001}),
    ] {
        let mut change = invalid;
        change["revision"] = json!(revision);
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
    ensure!(set.json()?["revision"] == json!(revision + 1), "{}", set.json()?);
    send(cx, Method::PUT, cx.reader(), &goals, &json!({"revision": revision + 1}))?.expect(200)?;
    Ok(())
}

fn fonts(cx: &Context<'_>) -> anyhow::Result<()> {
    let tv = tv(cx)?;
    let file = crate::repository().join("tests/fixtures/fonts/inter-latin.ttf");
    let bytes = std::fs::read(&file).with_context(|| format!("reading {}", file.display()))?;
    let added = cx
        .client
        .send_payload(
            Method::POST,
            cx.reader(),
            &format!("{ME}/fonts?name=inter-latin.ttf"),
            Payload::Raw("font/ttf", &bytes),
            &[],
        )?
        .expect(200)?;
    let id = text(added.json()?, "id")?;
    for (who, base) in [(cx.reader(), ME), (As::Cookie(&tv), TV)] {
        let list = format!("{base}/fonts");
        signed_out(cx, &Method::GET, &list, None)?;
        let listed = cx.client.get(who, &list)?.expect(200)?;
        ensure!(
            listed.json()?["fonts"].as_array().is_some_and(|f| f.len() == 1),
            "{}",
            listed.json()?
        );
        let path = format!("{base}/fonts/{id}");
        signed_out(cx, &Method::GET, &path, None)?;
        let file = cx.client.get(who, &path)?.expect(200)?;
        ensure!(
            file.header_values("content-type") == ["font/ttf"],
            "{:?}",
            file.header_values("content-type")
        );
        for missing in ["short", "font-nothing-like-this-one", &"f".repeat(65)] {
            refused(
                &cx.client.get(who, &format!("{base}/fonts/{missing}"))?,
                404,
                "font_not_found",
            )?;
        }
    }
    let path = format!("{ME}/fonts/{id}");
    for short in [format!("{ME}/fonts/short"), format!("{ME}/fonts/{}", "f".repeat(65))] {
        refused(
            &send(cx, Method::PUT, cx.reader(), &short, &json!({"family": "Mine"}))?,
            404,
            "font_not_found",
        )?;
        refused(&cx.client.delete(cx.reader(), &short)?, 404, "font_not_found")?;
    }
    body_refusals(cx, cx.reader(), &Method::PUT, &path, 1_000, "invalid_font_name")?;
    signed_out(cx, &Method::PUT, &path, Some(&json!({"family": "Mine"})))?;
    for family in ["", "   ", "Tab\there", &"n".repeat(81)] {
        refused(
            &send(cx, Method::PUT, cx.reader(), &path, &json!({"family": family}))?,
            422,
            "invalid_font_name",
        )?;
    }
    refused(
        &send(
            cx,
            Method::PUT,
            cx.reader(),
            &format!("{ME}/fonts/font-nothing-like-this-one"),
            &json!({"family": "Mine"}),
        )?,
        404,
        "font_not_found",
    )?;
    let renamed = send(cx, Method::PUT, cx.reader(), &path, &json!({"family": "  My Inter  "}))?.expect(200)?;
    ensure!(
        renamed.json()?["fonts"][0]["family"] == "My Inter",
        "{}",
        renamed.json()?
    );
    refused(
        &cx.client.send(Method::DELETE, cx.reader(), &path, None, &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    signed_out(cx, &Method::DELETE, &path, None)?;
    cx.client.delete(cx.reader(), &path)?.expect(204)?;
    refused(&cx.client.delete(cx.reader(), &path)?, 404, "font_not_found")?;
    refused(
        &cx.client.get(As::Cookie(&tv), &format!("{TV}/fonts/{id}"))?,
        404,
        "font_not_found",
    )?;
    Ok(())
}

fn fixture(path: &str) -> anyhow::Result<Vec<u8>> {
    let file = crate::repository().join("tests/fixtures").join(path);
    std::fs::read(&file).with_context(|| format!("reading {}", file.display()))
}

fn add_font(
    cx: &Context<'_>,
    who: As<'_>,
    query: &str,
    bytes: &[u8],
    headers: &[(&str, &str)],
) -> anyhow::Result<Reply> {
    let target = format!("{ME}/fonts{query}");
    let payload = Payload::Raw("application/octet-stream", bytes);
    cx.client.send_payload(Method::POST, who, &target, payload, headers)
}

/// The font with its `post` table's underline position set to `n`: the same font to a reader, another file to
/// the server.
fn variant(font: &[u8], n: u16) -> anyhow::Result<Vec<u8>> {
    let tables = usize::from(u16::from_be_bytes([font[4], font[5]]));
    let post = (0..tables)
        .map(|i| 12 + 16 * i)
        .find(|&at| &font[at..at + 4] == b"post")
        .context("the font has no post table")?;
    let offset = u32::from_be_bytes(font[post + 8..post + 12].try_into()?) as usize;
    let mut font = font.to_vec();
    font[offset + 8..offset + 10].copy_from_slice(&n.to_be_bytes());
    Ok(font)
}

/// Uploads in the order the server refuses them (origin, size, sign-in, the file), every format, the same font
/// twice, file names, a paired TV (which can't add) and the 40-font limit. Every font added is removed again.
fn adding_fonts(cx: &Context<'_>) -> anyhow::Result<()> {
    let ttf = fixture("fonts/inter-latin.ttf")?;
    let large = vec![0_u8; 10 * 1024 * 1024 + 1];
    refused(
        &add_font(cx, cx.reader(), "", &ttf, &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    refused(
        &add_font(cx, As::Nobody, "", &large, &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    refused(&add_font(cx, As::Nobody, "", &large, &[])?, 413, "font_too_large")?;
    for who in [
        As::Nobody,
        As::Cookie("wordperch-reader=forged"),
        As::Cookie("wordperch-reader=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"),
    ] {
        refused(&add_font(cx, who, "", &ttf, &[])?, 401, "sign_in_required")?;
        refused(&add_font(cx, who, "", b"not a font", &[])?, 401, "sign_in_required")?;
    }
    let mut damaged = ttf.clone();
    damaged.truncate(ttf.len() / 3);
    let unreadable: [&[u8]; 5] = [b"", b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n", b"OTTO", &damaged, &ttf[..200]];
    for bytes in unreadable {
        refused(&add_font(cx, cx.reader(), "", bytes, &[])?, 422, "font_unreadable")?;
    }
    for collection in ["ttc", "woff", "woff2"] {
        let bytes = fixture(&format!("formats/corpus/fonts/collection.{collection}"))?;
        refused(&add_font(cx, cx.reader(), "", &bytes, &[])?, 422, "font_collection")?;
    }
    let files = [
        "fonts/inter-latin.ttf",
        "fonts/inter-latin.woff",
        "fonts/inter-latin.woff2",
        "fonts/inter-latin-hmtx.woff2",
        "fonts/test-cff.otf",
        "fonts/test-cff2.otf",
        "fonts/test-han.woff2",
        "formats/corpus/fonts/cid.otf",
        "formats/corpus/fonts/odd-directory.ttf",
        "formats/corpus/fonts/transformed.woff2",
        "formats/corpus/fonts/composite.woff",
    ];
    let mut ids = Vec::new();
    for file in files {
        let name = file.rsplit('/').next().unwrap_or(file);
        let added = add_font(cx, cx.reader(), &format!("?name={name}"), &fixture(file)?, &[])?.expect(200)?;
        ids.push(text(added.json()?, "id")?.clone());
    }
    // WOFF2 with and without a transformed hmtx is one plain font, so the second is the first again.
    ensure!(ids[2] == ids[3], "{ids:?}");
    let again = add_font(cx, cx.reader(), "?name=again.ttf", &ttf, &[])?.expect(200)?;
    ensure!(
        again.json()?["id"] == ids[0] && again.json()?["fileName"] == "inter-latin.ttf",
        "{}",
        again.json()?
    );
    // A paired TV only reads fonts: it has no route to add one, and its cookie isn't a reader's.
    let tv = tv(cx)?;
    refused(&add_font(cx, As::Cookie(&tv), "", &ttf, &[])?, 401, "sign_in_required")?;
    ids.dedup();
    font_names_and_limit(cx, ids)
}

/// File names as the query decoder reads and the server cleans them, then fonts up to the limit, then removes every font.
/// `ids` are the fonts already added. Fonts of one family, slant and weight list in the order of their random IDs,
/// so the scenario keeps the IDs it was given rather than listing them.
fn font_names_and_limit(cx: &Context<'_>, mut ids: Vec<String>) -> anyhow::Result<()> {
    let base = fixture("formats/corpus/fonts/composite.ttf")?;
    let long = format!("?name={}%F0%9F%90%A6.ttf", "a".repeat(199));
    let names = [
        ("", "font"),
        ("?name=", "font"),
        ("?name=+++", "font"),
        ("?name=%09%20Tab%7Fbed%0A%20", "Tabbed"),
        ("?name=My%20Font%2Fbold%5C.ttf", "My Fontbold.ttf"),
        ("?name=Plus+sign.otf&name=second", "Plus sign.otf"),
        ("?other=1&name=Caf%C3%A9.woff2", "Caf\u{e9}.woff2"),
        (&long, ""),
    ];
    let first_named = ids.len();
    for (n, (query, expected)) in (1_u16..).zip(names) {
        let added = add_font(cx, cx.reader(), query, &variant(&base, n)?, &[])?.expect(200)?;
        let name = text(added.json()?, "fileName")?;
        ensure!(expected.is_empty() || name == expected, "{query}: {name}");
        ids.push(text(added.json()?, "id")?.clone());
    }
    // A query the decoder refuses or reads its own way: whatever the answer, a font it adds is kept.
    for (query, n) in [("?name=%zz", 100), ("?name=%FF.ttf", 101)] {
        let reply = add_font(cx, cx.reader(), query, &variant(&base, n)?, &[])?;
        if reply.status == 200 {
            ids.push(text(reply.json()?, "id")?.clone());
        }
    }
    for n in 200..200 + 40_u16.saturating_sub(u16::try_from(ids.len())?) {
        let added = add_font(cx, cx.reader(), "?name=fill.ttf", &variant(&base, n)?, &[])?.expect(200)?;
        ids.push(text(added.json()?, "id")?.clone());
    }
    refused(
        &add_font(cx, cx.reader(), "", &variant(&base, 300)?, &[])?,
        409,
        "font_limit",
    )?;
    // The same font again is still the one kept, even at the limit.
    let again = add_font(cx, cx.reader(), "", &variant(&base, 1)?, &[])?.expect(200)?;
    ensure!(again.json()?["id"] == ids[first_named], "{}", again.json()?);
    for id in &ids {
        cx.client
            .delete(cx.reader(), &format!("{ME}/fonts/{id}"))?
            .expect(204)?;
    }
    let listed = cx.client.get(cx.reader(), &format!("{ME}/fonts"))?.expect(200)?;
    ensure!(listed.json()?["fonts"] == json!([]), "{}", listed.json()?);
    Ok(())
}

fn shelves(cx: &Context<'_>) -> anyhow::Result<()> {
    let create = format!("{ME}/shelves");
    body_refusals(cx, cx.reader(), &Method::POST, &create, 20_000, "invalid_shelf")?;
    signed_out(cx, &Method::POST, &create, Some(&json!({"name": "Later"})))?;
    for invalid in [
        json!({"name": " "}),
        json!({"name": "x", "kind": "pile"}),
        json!({"name": "x", "kind": "smart"}),
        json!({"name": "x", "rules": {}}),
        json!({"name": "x", "kind": "smart", "rules": {}, "sort": "manual"}),
        json!({"name": "x", "kind": "smart", "rules": {}, "shared": true}),
        json!({"name": "x", "kind": "smart", "rules": {"minHours": 3, "maxHours": 2}}),
        json!({"name": "x", "kind": "smart", "rules": {"formats": ["scroll"]}}),
        json!({"name": "x", "kind": "smart", "rules": {"genres": ["a", "a"]}}),
        json!({"name": "x", "description": "d".repeat(501)}),
    ] {
        refused(
            &send(cx, Method::POST, cx.reader(), &create, &invalid)?,
            422,
            "invalid_shelf",
        )?;
    }
    let later = send(
        cx,
        Method::POST,
        cx.reader(),
        &create,
        &json!({"name": "  Later  ", "description": "  To read next ", "shared": true}),
    )?
    .expect(200)?;
    let later = text(later.json()?, "id")?;
    let smart = send(
        cx,
        Method::POST,
        cx.reader(),
        &create,
        &json!({"name": "Quick reads", "kind": "smart", "home": true,
            "rules": {"minHours": 0.0001, "maxHours": 2, "states": ["unread"], "addedWithinDays": 30}}),
    )?
    .expect(200)?;
    let smart = text(smart.json()?, "id")?;
    shelf_reads(cx, &later)?;
    shelf_changes(cx, &later, &smart)?;
    shelf_books(cx, &later, &smart)?;
    shelf_order(cx, &later, &smart)?;
    for id in [&later, &smart] {
        let path = format!("{ME}/shelves/{id}");
        refused(
            &cx.client.send(Method::DELETE, cx.reader(), &path, None, &[NO_ORIGIN])?,
            403,
            "untrusted_origin",
        )?;
        signed_out(cx, &Method::DELETE, &path, None)?;
        cx.client.delete(cx.reader(), &path)?.expect(204)?;
        refused(&cx.client.delete(cx.reader(), &path)?, 404, "shelf_not_found")?;
        refused(&cx.client.get(cx.reader(), &path)?, 404, "shelf_not_found")?;
    }
    refused(
        &cx.client.delete(cx.reader(), &format!("{ME}/shelves/short"))?,
        404,
        "shelf_not_found",
    )?;
    Ok(())
}

fn shelf_reads(cx: &Context<'_>, later: &str) -> anyhow::Result<()> {
    let tv = tv(cx)?;
    for (who, base) in [(cx.reader(), ME), (As::Cookie(&tv), TV)] {
        let path = format!("{base}/shelves/{later}");
        signed_out(cx, &Method::GET, &path, None)?;
        let shelf = cx.client.get(who, &path)?.expect(200)?;
        ensure!(
            shelf.json()?["mine"] == true && shelf.json()?["books"] == 0,
            "{}",
            shelf.json()?
        );
        for missing in ["short", "order", "shelf-nothing-like-this", &"s".repeat(65)] {
            refused(
                &cx.client.get(who, &format!("{base}/shelves/{missing}"))?,
                404,
                "shelf_not_found",
            )?;
        }
    }
    // Another reader of the household reads a shared collection, but can't change it.
    if let Some(other) = cx.state.get("other") {
        let path = format!("{ME}/shelves/{later}");
        let theirs = cx.client.get(As::Cookie(&other), &path)?.expect(200)?;
        ensure!(theirs.json()?["mine"] == false, "{}", theirs.json()?);
        refused(
            &send(cx, Method::PUT, As::Cookie(&other), &path, &json!({"name": "Mine now"}))?,
            404,
            "shelf_not_found",
        )?;
        refused(&cx.client.delete(As::Cookie(&other), &path)?, 404, "shelf_not_found")?;
    }
    Ok(())
}

fn shelf_changes(cx: &Context<'_>, later: &str, smart: &str) -> anyhow::Result<()> {
    let path = format!("{ME}/shelves/{later}");
    refused(
        &send(
            cx,
            Method::PUT,
            cx.reader(),
            &format!("{ME}/shelves/short"),
            &json!({"name": "x"}),
        )?,
        404,
        "shelf_not_found",
    )?;
    body_refusals(cx, cx.reader(), &Method::PUT, &path, 20_000, "invalid_shelf")?;
    signed_out(cx, &Method::PUT, &path, Some(&json!({"name": "x"})))?;
    refused(
        &send(
            cx,
            Method::PUT,
            cx.reader(),
            &path,
            &json!({"name": "x", "kind": "smart", "rules": {}}),
        )?,
        422,
        "invalid_shelf",
    )?;
    refused(
        &send(
            cx,
            Method::PUT,
            cx.reader(),
            &format!("{ME}/shelves/shelf-nothing-like-this"),
            &json!({"name": "x"}),
        )?,
        404,
        "shelf_not_found",
    )?;
    let changed = send(
        cx,
        Method::PUT,
        cx.reader(),
        &path,
        &json!({"name": "Later, maybe", "description": "", "sort": "title", "shared": true, "home": true}),
    )?
    .expect(200)?;
    ensure!(changed.json()?["description"].is_null(), "{}", changed.json()?);
    let rules = json!({"name": "Quick reads", "kind": "smart",
        "rules": {"minHours": 1.5e-7, "maxHours": 12345.5e-1, "authors": ["writer-1"], "ratings": ["loved", "unrated"]}});
    let changed = send(cx, Method::PUT, cx.reader(), &format!("{ME}/shelves/{smart}"), &rules)?.expect(200)?;
    ensure!(changed.json()?["books"].is_null(), "{}", changed.json()?);
    Ok(())
}

fn shelf_books(cx: &Context<'_>, later: &str, smart: &str) -> anyhow::Result<()> {
    let path = format!("{ME}/shelves/{later}/books");
    refused(
        &send(
            cx,
            Method::POST,
            cx.reader(),
            &format!("{ME}/shelves/short/books"),
            &json!({"add": ["a"]}),
        )?,
        404,
        "shelf_not_found",
    )?;
    body_refusals(cx, cx.reader(), &Method::POST, &path, 200_000, "invalid_shelf")?;
    signed_out(cx, &Method::POST, &path, Some(&json!({"add": ["a"]})))?;
    for invalid in [json!({}), json!({"add": [" "]}), json!({"remove": ["r".repeat(201)]})] {
        refused(
            &send(cx, Method::POST, cx.reader(), &path, &invalid)?,
            422,
            "invalid_shelf",
        )?;
    }
    refused(
        &send(
            cx,
            Method::POST,
            cx.reader(),
            &format!("{ME}/shelves/{smart}/books"),
            &json!({"add": ["a"]}),
        )?,
        422,
        "invalid_shelf",
    )?;
    let book = cx.book;
    let held = send(
        cx,
        Method::POST,
        cx.reader(),
        &path,
        &json!({"add": [book, "gone-book-1", book, "gone-book-2", "gone-book-3"], "remove": ["gone-book-3"]}),
    )?
    .expect(200)?;
    ensure!(held.json()?["books"] == 3, "{}", held.json()?);
    send(
        cx,
        Method::POST,
        cx.reader(),
        &path,
        &json!({"add": ["gone-book-4"], "remove": ["gone-book-1"]}),
    )?
    .expect(200)?;
    books_order(cx, &path, smart)
}

fn books_order(cx: &Context<'_>, path: &str, smart: &str) -> anyhow::Result<()> {
    let book = cx.book;
    let order = format!("{path}/order");
    refused(
        &send(
            cx,
            Method::PUT,
            cx.reader(),
            &format!("{ME}/shelves/short/books/order"),
            &json!({"ids": ["a"]}),
        )?,
        404,
        "shelf_not_found",
    )?;
    body_refusals(cx, cx.reader(), &Method::PUT, &order, 1_100_000, "invalid_shelf_order")?;
    signed_out(cx, &Method::PUT, &order, Some(&json!({"ids": ["a"]})))?;
    for invalid in [
        json!({"ids": []}),
        json!({"ids": [book, "gone-book-2"]}),
        json!({"ids": [book, "gone-book-2", "gone-book-4", "gone-book-4"]}),
        json!({"ids": [book, "gone-book-2", "gone-book-9"]}),
    ] {
        refused(
            &send(cx, Method::PUT, cx.reader(), &order, &invalid)?,
            422,
            "invalid_shelf_order",
        )?;
    }
    refused(
        &send(
            cx,
            Method::PUT,
            cx.reader(),
            &format!("{ME}/shelves/{smart}/books/order"),
            &json!({"ids": ["a"]}),
        )?,
        422,
        "invalid_shelf_order",
    )?;
    send(
        cx,
        Method::PUT,
        cx.reader(),
        &order,
        &json!({"ids": ["gone-book-4", book, "gone-book-2"]}),
    )?
    .expect(204)?;
    let shelf = cx
        .client
        .get(cx.reader(), path.trim_end_matches("/books"))?
        .expect(200)?;
    ensure!(shelf.json()?["books"] == 3, "{}", shelf.json()?);
    Ok(())
}

fn shelf_order(cx: &Context<'_>, later: &str, smart: &str) -> anyhow::Result<()> {
    let path = format!("{ME}/shelves/order");
    body_refusals(cx, cx.reader(), &Method::PUT, &path, 20_000, "invalid_shelf_order")?;
    signed_out(cx, &Method::PUT, &path, Some(&json!({"ids": [later]})))?;
    for invalid in [
        json!({"ids": [later]}),
        json!({"ids": [later, smart, "shelf-nothing-like-this"]}),
        json!({"ids": []}),
    ] {
        refused(
            &send(cx, Method::PUT, cx.reader(), &path, &invalid)?,
            422,
            "invalid_shelf_order",
        )?;
    }
    // The list names the reader's libraries; it shows the new order.
    let listed = cx.client.get(cx.reader(), &format!("{ME}/shelves"))?.expect(200)?;
    let mine: Vec<Value> = listed.json()?["mine"]
        .as_array()
        .context("no shelves")?
        .iter()
        .map(|s| s["id"].clone())
        .collect();
    let mut reversed = mine.clone();
    reversed.reverse();
    send(cx, Method::PUT, cx.reader(), &path, &json!({"ids": reversed}))?.expect(204)?;
    send(cx, Method::PUT, cx.reader(), &path, &json!({"ids": mine}))?.expect(204)?;
    Ok(())
}

fn marks(cx: &Context<'_>) -> anyhow::Result<()> {
    let tv = tv(cx)?;
    let book = cx.book;
    cx.client
        .put(cx.reader(), &format!("{ME}/books/{book}/marks"), &json!({"next": true}))?
        .expect(200)?;
    for (who, base) in [(cx.reader(), ME), (As::Cookie(&tv), TV)] {
        let path = format!("{base}/books/{book}/marks");
        signed_out(cx, &Method::GET, &path, None)?;
        let marks = cx.client.get(who, &path)?.expect(200)?;
        ensure!(marks.json()?["next"] == true, "{}", marks.json()?);
        cx.client
            .get(who, &format!("{base}/books/a-book-nobody-has/marks"))?
            .expect(200)?;
        refused(
            &cx.client.get(who, &format!("{base}/books/{}/marks", "b".repeat(65)))?,
            404,
            "book_not_found",
        )?;

        let up_next = format!("{base}/up-next");
        body_refusals(cx, who, &Method::PUT, &up_next, 8_000, "invalid_preferences")?;
        signed_out(cx, &Method::PUT, &up_next, Some(&json!({"books": []})))?;
        let many: Vec<String> = (0..201).map(|i| format!("book-{i}")).collect();
        for invalid in [
            json!({"books": many}),
            json!({"books": [""]}),
            json!({"books": ["b".repeat(65)]}),
        ] {
            refused(
                &send(cx, Method::PUT, who, &up_next, &invalid)?,
                422,
                "invalid_preferences",
            )?;
        }
        send(
            cx,
            Method::PUT,
            who,
            &up_next,
            &json!({"books": ["not-up-next", book, book]}),
        )?
        .expect(204)?;
        send(cx, Method::PUT, who, &up_next, &json!({"books": []}))?.expect(204)?;

        let seen = format!("{base}/inbox/seen");
        refused(
            &cx.client.send(Method::POST, who, &seen, None, &[NO_ORIGIN])?,
            403,
            "untrusted_origin",
        )?;
        signed_out(cx, &Method::POST, &seen, None)?;
        cx.client.send(Method::POST, who, &seen, None, &[])?.expect(204)?;
    }
    cx.client
        .put(
            cx.reader(),
            &format!("{ME}/books/{book}/marks"),
            &json!({"next": false}),
        )?
        .expect(200)?;
    Ok(())
}

fn feedback(cx: &Context<'_>) -> anyhow::Result<()> {
    // Both servers keep whole seconds, and an Inbox item is unread only when it is newer than the reader's last
    // look (the scenario before marks it seen). Start in a new second, so the owner's replies always count as unread.
    next_second();
    let sent = |body: Value| -> anyhow::Result<String> {
        let reply = cx
            .client
            .post(cx.reader(), &format!("{ME}/feedback"), &body)?
            .expect(201)?;
        text(reply.json()?, "id")
    };
    let idea = sent(json!({"kind": "idea", "body": "A darker night mode"}))?;
    // In a second of its own: Admin lists feedback newest first by the second alone, so two in one second on one
    // server and across two on the other would list in another order.
    next_second();
    let report = sent(json!({"kind": "book", "body": "Chapter 2 is missing", "bookId": cx.book}))?;
    let owner = cx.owner_cookie();
    let list = "/api/v2/admin/feedback";
    for who in [As::Nobody, cx.reader()] {
        refused(&cx.client.get(who, list)?, 403, "owner_required")?;
    }
    let listed = cx.client.get(As::Cookie(&owner), list)?.expect(200)?;
    ensure!(
        listed.json()?["items"].as_array().is_some_and(|i| i.len() >= 2),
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
    // The answers wait in the reader's Inbox.
    let inbox = cx.client.get(cx.reader(), &format!("{ME}/inbox"))?.expect(200)?;
    ensure!(
        inbox.json()?.to_string().contains("Your admin replied to your idea"),
        "{}",
        inbox.json()?
    );
    Ok(())
}

/// The owner's changes refuse a page from elsewhere, a reader, an ID of the wrong shape, a bad body and an unknown
/// item, in that order; then what they say.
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

/// Waits for the wall clock's next whole second.
pub(crate) fn next_second() {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    std::thread::sleep(std::time::Duration::from_nanos(
        1_000_000_000 - u64::from(now.subsec_nanos()) + 20_000_000,
    ));
}
