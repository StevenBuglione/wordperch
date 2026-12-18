//! A reader's export: the one-use link a phone hands to its browser, and the file itself by that link or by the
//! reader's session, in each format and choice. Every refusal is asked in the order the server checks.
//!
//! A ZIP reply is compared by its entries (names, order and text, with times masked), not its bytes.

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::{Context, Scenario, refused, text};
use crate::client::{As, Reply};

const LINK: &str = "/api/v2/me/export-link";
const EXPORT: &str = "/api/v2/me/export";

/// Notes on one passage: one with words of its own, and two without, whose Markdown files the export has to tell
/// apart by their IDs.
const NOTES: [(&str, &str); 3] = [
    (
        "7d1f0c2a-4b8e-4c1d-9a3e-5f6b7c8d9e01",
        "A thought worth keeping #Idea #to-do",
    ),
    ("8e2a1d3b-4b8e-4c1d-9a3e-5f6b7c8d9e02", ""),
    ("9f3b2e4c-4b8e-4c1d-9a3e-5f6b7c8d9e03", " "),
];

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "an export link refuses in order",
            run: link_refusals,
        },
        Scenario {
            name: "the export by session and by link",
            run: export,
        },
        Scenario {
            name: "the export's formats and choices",
            run: choices,
        },
    ]
}

fn link_refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    let c = cx.client;
    let elsewhere = [("Origin", "https://elsewhere.example")];
    let reply = c.send(Method::POST, cx.reader(), LINK, Some(&json!({})), &elsewhere)?;
    refused(&reply, 403, "untrusted_origin")?;
    refused(
        &c.post_raw(cx.reader(), LINK, "text/plain", b"zip")?,
        415,
        "expected_json",
    )?;
    let large = format!("{{\"folder\": \"{}\"}}", "a".repeat(2_000));
    refused(
        &c.post_raw(cx.reader(), LINK, "application/json", large.as_bytes())?,
        413,
        "request_too_large",
    )?;
    refused(
        &c.post_raw(cx.reader(), LINK, "application/json", b"{")?,
        400,
        "invalid_export",
    )?;
    refused(
        &c.post(cx.reader(), LINK, &json!({"everything": true}))?,
        400,
        "invalid_export",
    )?;
    // The choices are checked before the session.
    refused(
        &c.post(As::Nobody, LINK, &json!({"format": "pdf"}))?,
        422,
        "invalid_export",
    )?;
    refused(&c.post(cx.reader(), LINK, &json!({"book": ""}))?, 422, "invalid_export")?;
    refused(
        &c.post(cx.reader(), LINK, &json!({"book": "b".repeat(65)}))?,
        422,
        "invalid_export",
    )?;
    refused(&c.post(As::Nobody, LINK, &json!({}))?, 401, "sign_in_required")?;
    let reply = c.send(Method::POST, As::Nobody, LINK, None, &[])?;
    refused(&reply, 401, "sign_in_required")
}

/// A link for `choices`, and its ticket.
fn ticket(cx: &Context<'_>, choices: &Value) -> anyhow::Result<String> {
    let reply = cx.client.post(cx.reader(), LINK, choices)?.expect(200)?;
    let path = text(reply.json()?, "path")?;
    path.strip_prefix("api/v2/me/export?ticket=")
        .map(str::to_owned)
        .with_context(|| format!("unexpected link {path}"))
}

/// The names of a ZIP reply's entries, in order.
fn names(reply: &Reply) -> anyhow::Result<Vec<String>> {
    let entries = reply.json()?["zip"].as_array().context("expected a ZIP reply")?;
    Ok(entries
        .iter()
        .filter_map(|e| e["name"].as_str().map(str::to_owned))
        .collect())
}

fn disposition(reply: &Reply) -> String {
    reply.header_values("content-disposition").join(" | ")
}

/// The notes, each written in a second of its own: lists ordered by when a note changed (MCP's `list_highlights`)
/// then show them in the same order on every install, however the writes fall across a second's boundary.
fn notes(cx: &Context<'_>) -> anyhow::Result<()> {
    let (_, href) = cx.chapter()?;
    for (n, (id, body)) in NOTES.into_iter().enumerate() {
        if n > 0 {
            next_second();
        }
        let note =
            json!({"id": id, "href": href, "start": 0, "end": 12, "quote": "Opening words\nof the book", "body": body});
        cx.client
            .post(cx.reader(), &format!("/api/v2/books/{}/notes", cx.book), &note)?
            .expect(201)?;
    }
    Ok(())
}

/// Waits until the clock's whole second is past the one it reads now: a write after this is stamped later than any
/// write that finished before it.
fn next_second() {
    let since = |t: std::time::SystemTime| t.duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let now = since(std::time::SystemTime::now());
    let wait = std::time::Duration::from_secs(now.as_secs() + 1).saturating_sub(now);
    std::thread::sleep(wait + std::time::Duration::from_millis(5));
}

fn export(cx: &Context<'_>) -> anyhow::Result<()> {
    notes(cx)?;
    let c = cx.client;
    refused(&c.get(As::Nobody, EXPORT)?, 401, "sign_in_required")?;
    let everything = c.get(cx.reader(), EXPORT)?.expect(200)?;
    let all = [
        "README.txt",
        "notes.md",
        "reading.csv",
        "chapters.csv",
        "goodreads.csv",
        // The model runs `serve.py` seeds (`assistant_rows`, `ai_rows`).
        "intelligence.json",
        "ask.json",
        "wordperch.json",
    ];
    ensure!(
        names(&everything)? == all,
        "unexpected entries {:?}",
        names(&everything)?
    );
    ensure!(disposition(&everything) == "attachment; filename=wordperch-data.zip");

    // A link works once, without a session, and only for five minutes.
    let once = ticket(cx, &json!({}))?;
    let by_link = c.get(As::Nobody, &format!("{EXPORT}?ticket={once}"))?.expect(200)?;
    ensure!(names(&by_link)? == all);
    refused(
        &c.get(As::Nobody, &format!("{EXPORT}?ticket={once}"))?,
        401,
        "sign_in_required",
    )?;
    let unknown = "A".repeat(43);
    refused(
        &c.get(cx.reader(), &format!("{EXPORT}?ticket={unknown}"))?,
        401,
        "sign_in_required",
    )?;
    // A ticket of any other length isn't one: the session decides.
    refused(
        &c.get(As::Nobody, &format!("{EXPORT}?ticket=short"))?,
        401,
        "sign_in_required",
    )?;
    c.get(cx.reader(), &format!("{EXPORT}?ticket=short"))?.expect(200)?;
    // An empty body is an empty choice: everything.
    let reply = c.send(Method::POST, cx.reader(), LINK, None, &[])?.expect(200)?;
    let path = text(reply.json()?, "path")?;
    c.get(As::Nobody, &format!("/{path}"))?.expect(200)?;
    Ok(())
}

fn choices(cx: &Context<'_>) -> anyhow::Result<()> {
    let c = cx.client;
    let fetch = |choices: Value| -> anyhow::Result<Reply> {
        let ticket = ticket(cx, &choices)?;
        c.get(As::Nobody, &format!("{EXPORT}?ticket={ticket}"))?.expect(200)
    };
    let json = fetch(json!({"format": "json"}))?;
    ensure!(
        json.json()?["format"] == "wordperch-reader-archive",
        "expected wordperch.json alone"
    );
    ensure!(disposition(&json) == "attachment; filename=wordperch-data.json");

    let markdown = fetch(json!({"format": "markdown", "folder": "  My: Vault.. "}))?;
    ensure!(disposition(&markdown) == "attachment; filename=wordperch-data-markdown.zip");
    ensure!(
        names(&markdown)?.iter().all(|n| n.starts_with("My Vault/")),
        "{:?}",
        names(&markdown)?
    );

    let one = fetch(json!({"book": cx.book, "reading": false}))?;
    ensure!(
        names(&one)?
            == [
                "README.txt",
                "notes.md",
                "intelligence.json",
                "ask.json",
                "wordperch.json"
            ],
        "{:?}",
        names(&one)?
    );
    fetch(json!({"book": cx.book, "format": "markdown", "folder": ""}))?;
    fetch(json!({"book": cx.book, "notes": false, "ask": false}))?;
    let gone = fetch(json!({"book": "a-book-this-server-never-had", "format": "json"}))?;
    ensure!(disposition(&gone) == "attachment; filename=wordperch-a-book-no-longer-on-the-server.json");
    let bare = fetch(json!({"notes": false, "reading": false, "ask": false}))?;
    ensure!(names(&bare)? == ["README.txt", "wordperch.json"], "{:?}", names(&bare)?);
    Ok(())
}
