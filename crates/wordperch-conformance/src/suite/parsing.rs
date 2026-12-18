//! What the server reads from a request that doesn't parse plainly (#270, M10 slice S3c): a JSON body as
//! kotlinx.serialization reads it (its leniency, a key given twice, text that isn't UTF-8), a query string as Ktor
//! decodes it on Netty, headers as ISO-8859-1, an MCP body as `parseToJsonElement` reads it, a metadata bundle as the
//! JDK's `ZipInputStream` walks it, and a slot of the sign-in wall written in another script's digits.
//!
//! The front door used to hand each of these to Kotlin; it now answers them itself, so a comparison checks Rust's
//! replies byte for byte against Kotlin's. Replies the contract doesn't declare (Ktor's plain-text 400 and 500, an MCP
//! reply whose `id` is a bare word) are compared but not judged ([`crate::client::Client::unlisted`]).

use anyhow::{Context as _, ensure};
use reqwest::Method;

use super::{Context, Scenario, refused};
use crate::client::{As, NO_ORIGIN, Payload, Reply};

/// A key for a bundle's dry run, sent first of two.
const KEY: &str = "5ef03c00-0000-4000-8000-000000000001";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a JSON body is read as kotlinx reads it",
            run: bodies,
        },
        Scenario {
            name: "a query is decoded as Ktor decodes it",
            run: queries,
        },
        Scenario {
            name: "headers are read as ISO-8859-1",
            run: headers,
        },
        Scenario {
            name: "an MCP body is read as kotlinx reads it",
            run: mcp,
        },
        Scenario {
            name: "a metadata bundle is walked as the JDK walks it",
            run: bundles,
        },
        Scenario {
            name: "a slot of the sign-in wall in another script's digits",
            run: wall,
        },
    ]
}

fn json_body(cx: &Context<'_>, who: As<'_>, method: &Method, path: &str, body: &[u8]) -> anyhow::Result<Reply> {
    cx.client
        .send_payload(method.clone(), who, path, Payload::Raw("application/json", body), &[])
}

fn bodies(cx: &Context<'_>) -> anyhow::Result<()> {
    let other = cx
        .state
        .get("other")
        .context("the admission scenario admitted no second reader")?;
    let who = As::Cookie(&other);
    let goals = "/api/v2/me/stats/goals";
    let put = Method::PUT;
    // kotlinx refuses these: a fraction for an `Int`, a key it doesn't know, a second copy of a key that isn't the
    // member's type, a trailing comma, an unquoted word, a top-level array.
    for body in [
        r#"{"revision":0,"booksPerYear":1.5}"#,
        r#"{"revision":0,"pagesPerDay":1}"#,
        r#"{"revision":0,"revision":"x"}"#,
        r#"{"revision":0,}"#,
        r#"{"revision":zero}"#,
        "[]",
        "",
    ] {
        refused(&json_body(cx, who, &put, goals, body.as_bytes())?, 400, "invalid_goals")?;
    }
    // And reads these: a quoted number, an exponent, a key given twice (the last copy counts), `null` for a number
    // that may be left out.
    for body in [
        r#"{"revision":"0","booksPerYear":"12"}"#,
        r#"{"revision":0,"minutesPerDay":3e1}"#,
        r#"{"revision":0,"booksPerYear":12,"booksPerYear":13}"#,
        r#"{"revision":0,"booksPerYear":null} "#,
    ] {
        let reply = json_body(cx, who, &put, goals, body.as_bytes())?;
        ensure!(reply.status != 400, "{body}: refused as {}", reply.status);
    }
    // Text that isn't UTF-8 throws out of Kotlin's reader: Ktor's 500, with the decoder's message.
    for body in [&b"{\"revision\":\"\xff\"}"[..], b"{\"revision\":\"\xe2\x82\"}"] {
        let reply = cx
            .client
            .unlisted_payload(put.clone(), who, goals, Payload::Raw("application/json", body), &[])?;
        ensure!(reply.status == 500, "a body that isn't UTF-8: {}", reply.status);
    }
    Ok(())
}

fn queries(cx: &Context<'_>) -> anyhow::Result<()> {
    // A query Netty can't decode fails any route that matches, before anything else is asked: Ktor's plain 400.
    for (who, target) in [
        (As::Nobody, "/api/v2/me?x=%zz"),
        (As::Nobody, "/health/live?%"),
        (As::Nobody, "/api/v2/release?a=%e"),
        (As::Nobody, "/reader/missing.js?x=%ZZ"),
        (cx.reader(), "/api/v2/highlights?from=%ZZ"),
        (cx.reader(), "/api/v2/books?wpm=%G0"),
    ] {
        let reply = cx.client.unlisted(Method::GET, who, target, &[])?;
        ensure!(reply.status == 400, "GET {target}: {}", reply.status);
    }
    // A byte that isn't UTF-8 decodes leniently; a name without `=` has an empty value; `+` is a space and the first
    // of two values counts; digits of another script are digits.
    for target in [
        "/api/v2/search?q=%e9",
        "/api/v2/search?q=lantern+keeper&q=other",
        "/api/v2/highlights?from",
        "/api/v2/books?wpm=%D9%A2%D9%A5%D9%A0",
        "/api/v2/books?wpm=%D9%A2%D9%A5",
        "/api/v2/books?query&sort=title",
    ] {
        cx.client.get(cx.reader(), target)?;
    }
    refused(
        &cx.client.get(cx.reader(), "/api/v2/highlights?from")?,
        422,
        "invalid_highlight_query",
    )
}

/// A dry run of a bundle no edition holds.
fn bundle() -> Vec<u8> {
    let manifest = manifest(r#""quoteStart": 0"#);
    entry(
        0,
        0,
        (crc32fast(manifest.as_bytes()), 0, len(manifest.as_bytes())),
        NAME,
        manifest.as_bytes(),
    )
}

fn import(cx: &Context<'_>, query: &str, bundle: &[u8], headers: &[(&str, &str)]) -> anyhow::Result<Reply> {
    cx.client.send_payload(
        Method::POST,
        cx.reader(),
        &format!("/api/v2/metadata/imports{query}"),
        Payload::Raw("application/zip", bundle),
        headers,
    )
}

fn headers(cx: &Context<'_>) -> anyhow::Result<()> {
    // A key outside ASCII is no key: the import needs one to be kept.
    refused(
        &import(cx, "?dryRun=false", &bundle(), &[("Idempotency-Key", "clé")])?,
        422,
        "invalid_enrichment_import",
    )?;
    // Of two keys, the first counts.
    import(
        cx,
        "",
        &bundle(),
        &[("Idempotency-Key", KEY), ("Idempotency-Key", "not a key")],
    )?
    .expect(200)?;
    // An `Origin` whose host isn't ASCII has no host to match.
    let Some(token) = cx.state.get("agent") else {
        anyhow::bail!("the MCP scenarios made no token");
    };
    cx.pace("agents", 4)?;
    let ping = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
    for origin in ["http://hést.example", "http://127.0.0.1\u{a0}"] {
        let reply = cx.client.mcp(Some(&token), ping, &[("Origin", origin)])?;
        ensure!(reply.status == 403, "Origin {origin}: {}", reply.status);
    }
    Ok(())
}

fn mcp_raw(cx: &Context<'_>, token: &str, body: &[u8]) -> anyhow::Result<Reply> {
    let bearer = format!("Bearer {token}");
    cx.client.unlisted_payload(
        Method::POST,
        As::Nobody,
        "/mcp",
        Payload::Raw("application/json", body),
        &[
            NO_ORIGIN,
            ("Authorization", &bearer),
            ("Accept", "application/json, text/event-stream"),
        ],
    )
}

fn mcp(cx: &Context<'_>) -> anyhow::Result<()> {
    let token = cx.state.get("agent").context("the MCP scenarios made no token")?;
    let call = |arguments: &str| {
        format!(
            r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"get_study_cards","arguments":{arguments}}}}}"#
        )
    };
    let bodies = [
        // A bare word is a literal, sent back as written; a lone surrogate is half a character.
        r#"{"jsonrpc":"2.0","id":hello,"method":"ping"}"#.to_owned(),
        r#"{"jsonrpc":"2.0","id":"\ud800","method":"ping"}"#.to_owned(),
        r#"{"jsonrpc":2.0,"id":1,"method":"ping"}"#.to_owned(),
        r#"{"jsonrpc":"2.0","id":1,"method":"ping",}"#.to_owned(),
        r#"[{"jsonrpc":"2.0","id":1,"method":"ping"}]x"#.to_owned(),
        // A literal is written back as kotlinx writes one: `1E2` as a `Double`; one that isn't finite throws.
        r#"{"jsonrpc":"2.0","id":1E2,"method":"ping"}"#.to_owned(),
        r#"{"jsonrpc":"2.0","id":1e400,"method":"ping"}"#.to_owned(),
        r#"{"jsonrpc":"2.0","id":NaN}"#.to_owned(),
        r#"{"jsonrpc":"1.0","id":-Infinity}"#.to_owned(),
        r#"{"jsonrpc":"2.0","id":1e999,"method":"tools/call","params":{"name":"get_study_cards"}}"#.to_owned(),
        // Numbers and flags as kotlinx reads a literal: an exponent, `1e` (one), a fraction, `TRUE`, `falſe`.
        call(r#"{"limit":1e1}"#),
        call(r#"{"limit":1e}"#),
        call(r#"{"limit":10e-1}"#),
        call(r#"{"limit":1.0}"#),
        call(r#"{"limit":"5"}"#),
        call(r#"{"limit":2147483648}"#),
        call(r#"{"due_only":TRUE}"#),
        call(r#"{"due_only":"true"}"#),
        call(r#"{"due_only":yes}"#),
        call("{\"due_only\":fal\u{17f}e}"),
        call(r#"{"limit":1,"limit":2}"#),
    ];
    cx.pace("agents", u32::try_from(bodies.len())?)?;
    for body in &bodies {
        mcp_raw(cx, &token, body.as_bytes())?;
    }
    Ok(())
}

const NAME: &[u8] = b"manifest.json";

fn crc32fast(data: &[u8]) -> u32 {
    let mut crc = !0_u32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn len(data: &[u8]) -> u32 {
    u32::try_from(data.len()).unwrap_or(u32::MAX)
}

/// A manifest for an edition no server holds, with `quote` where the first field's `quoteStart` goes.
fn manifest(quote: &str) -> String {
    format!(
        r#"{{"format":"wordperch-metadata-bundle-v1","mode":"filtered","sourceSha256":"{}","textVersion":"t","fields":[
        {{"fieldKey":"summary/elsewhere","origin":"imported","valueText":"Elsewhere.","quote":"","quoteHref":"",{quote},
        "quoteEnd":0,"maxInputSpineIndex":0,"maxInputHref":"","maxInputEndUtf16":0,"language":"en",
        "recipe":"chapter_summary","protected":false}}]}}"#,
        "0".repeat(64)
    )
}

/// A local header and its data: `flags`, `method`, the CRC and sizes it gives, the name and the bytes.
fn entry(flags: u16, method: u16, sums: (u32, u32, u32), name: &[u8], data: &[u8]) -> Vec<u8> {
    let mut out = b"PK\x03\x04".to_vec();
    for half in [20, flags, method, 0, 0] {
        out.extend_from_slice(&half.to_le_bytes());
    }
    for word in [sums.0, sums.1, sums.2] {
        out.extend_from_slice(&word.to_le_bytes());
    }
    out.extend_from_slice(&u16::try_from(name.len()).unwrap_or(0).to_le_bytes());
    out.extend_from_slice(&0_u16.to_le_bytes());
    out.extend_from_slice(name);
    out.extend_from_slice(data);
    out
}

fn words(out: &mut Vec<u8>, words: &[u32]) {
    for word in words {
        out.extend_from_slice(&word.to_le_bytes());
    }
}

/// Bundles the JDK reads a manifest from, and bundles it refuses.
fn walks() -> (Vec<Vec<u8>>, Vec<Vec<u8>>) {
    let text = manifest(r#""quoteStart":0"#).into_bytes();
    let (crc, size) = (crc32fast(&text), len(&text));
    let packed = miniz_oxide::deflate::compress_to_vec(&text, 6);
    let plen = len(&packed);
    let stored = entry(0, 0, (crc, 0, size), NAME, &text);
    let described = |tail: &[u32]| {
        let mut out = entry(8, 8, (0, 0, 0), NAME, &packed);
        words(&mut out, tail);
        out
    };
    let lenient = |quote: &str| {
        let text = manifest(quote).into_bytes();
        entry(0, 0, (crc32fast(&text), 0, len(&text)), NAME, &text)
    };
    let read = vec![
        stored.clone(),
        [stored.clone(), b"PK\x03\x04 too short".to_vec()].concat(),
        entry(0, 8, (crc, plen, size), NAME, &packed),
        described(&[0x0807_4b50, crc, plen, size]),
        described(&[crc, plen, size, 0]),
        [entry(0, 0, (7, 3, 0), b"a", b""), stored.clone()].concat(),
        // kotlinx reads a quoted number, and every copy of a key, keeping the last.
        lenient(r#""quoteStart":"0""#),
        lenient(r#""quoteStart":1,"quoteStart":0"#),
    ];
    let refused = vec![
        described(&[crc, plen, size]),
        entry(0, 8, (crc, plen + 1, size), NAME, &packed),
        entry(0, 0, (crc ^ 1, size, size), NAME, &text),
        entry(1, 0, (crc, size, size), NAME, &text),
        entry(8, 0, (crc, size, size), NAME, &text),
        entry(0, 12, (crc, size, size), NAME, &text),
        [entry(0, 0, (0, 0, 0), b"\xff", b""), stored].concat(),
        entry(0, 0, (crc, size, size), NAME, &text[..10]),
        lenient(r#""quoteStart":0,"extra":1"#),
        lenient(r#""quoteStart":"x","quoteStart":0"#),
        lenient(r#""quoteStart":0.0"#),
    ];
    (read, refused)
}

fn bundles(cx: &Context<'_>) -> anyhow::Result<()> {
    let (read, refusals) = walks();
    for (n, bundle) in read.iter().enumerate() {
        let reply = import(cx, "", bundle, &[])?;
        ensure!(
            reply.status == 200 && reply.json()?["unbound"] == 1,
            "bundle {n} read: {} {:?}",
            reply.status,
            reply.body
        );
    }
    for (n, bundle) in refusals.iter().enumerate() {
        refused(&import(cx, "", bundle, &[])?, 422, "invalid_enrichment_import")
            .with_context(|| format!("bundle {n} refused"))?;
    }
    Ok(())
}

fn wall(cx: &Context<'_>) -> anyhow::Result<()> {
    let plain = cx.client.get(As::Nobody, "/api/v2/showcase/0")?;
    for slot in ["%D9%A0", "%D9%A0%D9%A0", "-%D9%A0", "%EF%BC%90"] {
        let reply = cx.client.get(As::Nobody, &format!("/api/v2/showcase/{slot}"))?;
        ensure!(
            reply.status == plain.status,
            "slot {slot}: {} where slot 0 is {}",
            reply.status,
            plain.status
        );
    }
    Ok(())
}
