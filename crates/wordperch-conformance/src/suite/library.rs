//! Connecting the first library and replacing its source, with the Kavita stand-in's administrators' keys.
//!
//! On the prepared install, which already has its library, every refusal is asked in the order the server checks,
//! a reconnect records the installation, and a replacement is reviewed but never activated, so later scenarios keep
//! their readers. The fresh install (`serve.py` starts one per server, with no library) connects the stand-in,
//! replaces it with the same Kavita under another address, and shows that the reads that need the served library
//! (the reader's shelf, their Home) follow it to the new source.

use std::time::{Duration, Instant};

use anyhow::{bail, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::owner::owner_body_refusals;
use super::{Context, Scenario, cookie, refused, text};
use crate::client::As;

const CONNECT: &str = "/api/v2/admin/library";
const PREVIEW: &str = "/api/v2/admin/library/replacement/preview";
const ACTIVATE: &str = "/api/v2/admin/library/replacement/activate";
/// An administrator of the stand-in's installation, and one of another installation at the same address
/// (`intelligence_demo.KAVITA_ADMINS`).
const ADMIN: &str = "synthetic-admin";
const MOVED: &str = "synthetic-admin-moved";
const READER: &str = "synthetic-reader";
/// Nothing listens here, so Kavita is unavailable.
const NOWHERE: &str = "http://127.0.0.1:1";
const UNKNOWN: &str = "00000000-0000-4000-8000-000000000000";

/// Scenarios on the prepared install.
pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "connecting the library and its refusals",
            run: connect_refusals,
        },
        Scenario {
            name: "reviewing a replacement and its refusals",
            run: replacement_refusals,
        },
    ]
}

/// Scenarios on the fresh install, in order.
pub(super) fn fresh() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a fresh install connects its library",
            run: connect_fresh,
        },
        Scenario {
            name: "the owner replaces the library's source",
            run: replace,
        },
    ]
}

fn configuration(origin: &str, key: &str) -> Value {
    json!({"origin": origin, "authKey": key})
}

/// The stand-in's address under another name: the same Kavita, another source.
fn elsewhere(cx: &Context<'_>) -> String {
    cx.descriptor.kavita.replace("127.0.0.1", "localhost")
}

/// The refusals the three routes share once the body is read: an address too long and a key of the wrong shape (422
/// `invalid_library_configuration`), then an address that isn't a plain Kavita origin
/// (`invalid_kavita_origin`).
fn shape_refusals(cx: &Context<'_>, path: &str) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    let post = |body: Value| cx.client.post(As::Cookie(&owner), path, &body);
    let long = format!("https://{}.example", "k".repeat(760));
    refused(
        &post(configuration(&long, ADMIN))?,
        422,
        "invalid_library_configuration",
    )?;
    refused(
        &post(configuration(&cx.descriptor.kavita, "short"))?,
        422,
        "invalid_library_configuration",
    )?;
    refused(
        &post(configuration(&cx.descriptor.kavita, "has space"))?,
        422,
        "invalid_library_configuration",
    )?;
    for origin in [
        "https://kavita.example/a/../b",
        "ftp://kavita.example",
        "https://kavita.example?x",
    ] {
        refused(&post(configuration(origin, ADMIN))?, 422, "invalid_kavita_origin")?;
    }
    Ok(())
}

fn connect_refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    owner_body_refusals(cx, &Method::POST, CONNECT, 2_048, "invalid_library_configuration")?;
    shape_refusals(cx, CONNECT)?;
    let owner = cx.owner_cookie();
    let post = |body: Value| cx.client.post(As::Cookie(&owner), CONNECT, &body);
    let kavita = &cx.descriptor.kavita;
    refused(
        &post(configuration("https://elsewhere.example", ADMIN))?,
        409,
        "kavita_origin_already_bound",
    )?;
    // The same address again: a reader's key sees the libraries, and an administrator's records the installation.
    let again = post(configuration(&format!("{kavita}//"), &format!("\t{READER} ")))?.expect(200)?;
    ensure!(again.json()?["version"] == json!("0.9.1.4"), "{}", again.json()?);
    let found = json!({"libraries": ["Stories"], "books": 1, "titles": ["The Lantern"]});
    ensure!(again.json()?["found"] == found, "{}", again.json()?);
    let admin = post(configuration(kavita, ADMIN))?.expect(200)?;
    ensure!(admin.json()?["version"] == json!("v0.9.1.4"), "{}", admin.json()?);
    post(configuration(kavita, ADMIN))?.expect(200)?;
    // Another installation now answers there: the source changed under it.
    refused(&post(configuration(kavita, MOVED))?, 409, "source_changed")
}

fn replacement_refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    owner_body_refusals(cx, &Method::POST, PREVIEW, 2_048, "invalid_library_configuration")?;
    shape_refusals(cx, PREVIEW)?;
    let owner = cx.owner_cookie();
    let post = |path: &str, body: Value| cx.client.post(As::Cookie(&owner), path, &body);
    refused(
        &post(PREVIEW, configuration(NOWHERE, ADMIN))?,
        503,
        "upstream_unavailable",
    )?;
    refused(
        &post(PREVIEW, configuration(&elsewhere(cx), READER))?,
        403,
        "kavita_admin_required",
    )?;
    let review = post(PREVIEW, configuration(&elsewhere(cx), ADMIN))?.expect(200)?;
    let body = review.json()?;
    ensure!(
        body["currentGeneration"] == json!(1)
            && body["nextGeneration"] == json!(2)
            && body["availableLibraries"] == json!(1)
            && body["matchesCurrentInstallation"] == json!(true),
        "{body}"
    );
    let id = text(body, "reviewId")?;
    owner_body_refusals(cx, &Method::POST, ACTIVATE, 2_048, "invalid_library_configuration")?;
    let activate = |id: &str, key: &str| post(ACTIVATE, json!({"reviewId": id, "authKey": key}));
    for (id, key) in [("not-a-review", ADMIN), (&*id.to_uppercase(), ADMIN), (&*id, "short")] {
        refused(&activate(id, key)?, 422, "invalid_source_review")?;
    }
    refused(&activate(UNKNOWN, ADMIN)?, 409, "source_review_expired")?;
    refused(&activate(&id, READER)?, 403, "kavita_admin_required")?;
    // The address now answers for another installation than the one reviewed.
    refused(&activate(&id, MOVED)?, 409, "source_review_target_changed")
}

/// The owner invites the stand-in's reader, who signs in with the invitation: their cookie.
fn sign_in(cx: &Context<'_>) -> anyhow::Result<String> {
    let owner = cx.owner_cookie();
    let invited = cx
        .client
        .post(
            As::Cookie(&owner),
            "/api/v2/admin/reader-invitations",
            &json!({"upstreamName": "reader"}),
        )?
        .expect(201)?;
    let code = text(invited.json()?, "code")?;
    cx.pace("reader-sign-in", 1)?;
    let signed = cx
        .client
        .post(
            As::Nobody,
            "/api/v2/auth/kavita",
            &json!({"key": READER, "invitation": code}),
        )?
        .expect(200)?;
    cookie(&signed, "wordperch-reader")
}

/// Reads that need the library the server serves: once the reader's shelf is indexed, their Home.
fn library_reads(cx: &Context<'_>, reader: &str) -> anyhow::Result<()> {
    let deadline = Instant::now() + Duration::from_secs(30);
    cx.client.wait_for(As::Cookie(reader), "/api/v2/books", 30, |reply| {
        reply.status != 200 || reply.body.as_ref().is_some_and(|b| !b["counts"].is_null()) || Instant::now() > deadline
    })?;
    cx.client.get(As::Cookie(reader), "/api/v2/books")?.expect(200)?;
    cx.client.get(As::Cookie(reader), "/api/v2/home")?.expect(200)?;
    Ok(())
}

/// The sign-in wall as a fresh install shows it: empty, with no slot, before its library is connected and once it is
/// served (its catalogue has no book to open a cover of).
fn empty_wall(cx: &Context<'_>) -> anyhow::Result<()> {
    let wall = cx.client.get(As::Nobody, "/api/v2/showcase")?.expect(200)?;
    ensure!(wall.json()?["covers"] == json!([]), "{}", wall.json()?);
    refused(&cx.client.get(As::Nobody, "/api/v2/showcase/0")?, 404, "book_not_found")
}

fn library_configured(cx: &Context<'_>) -> anyhow::Result<bool> {
    let reply = cx.client.get(As::Nobody, "/api/v2/capabilities")?.expect(200)?;
    match reply.json()?["libraryConfigured"].as_bool() {
        Some(configured) => Ok(configured),
        None => bail!("no libraryConfigured in {}", reply.json()?),
    }
}

fn connect_fresh(cx: &Context<'_>) -> anyhow::Result<()> {
    ensure!(!library_configured(cx)?, "a fresh install serves a library");
    empty_wall(cx)?;
    let owner = cx.owner_cookie();
    let post = |path: &str, body: Value| cx.client.post(As::Cookie(&owner), path, &body);
    let kavita = &cx.descriptor.kavita;
    // Kavita is asked before the server finds there is nothing to replace.
    refused(
        &post(PREVIEW, configuration(kavita, ADMIN))?,
        409,
        "source_not_configured",
    )?;
    refused(
        &post(ACTIVATE, json!({"reviewId": UNKNOWN, "authKey": ADMIN}))?,
        409,
        "source_review_expired",
    )?;
    refused(
        &post(CONNECT, configuration(NOWHERE, ADMIN))?,
        503,
        "upstream_unavailable",
    )?;
    let connected = post(CONNECT, configuration(&format!("{kavita}/"), &format!(" {ADMIN}")))?.expect(200)?;
    let expected = json!({"version": "v0.9.1.4", "configured": true,
        "found": {"libraries": ["Stories"], "books": 1, "titles": ["The Lantern"]}});
    ensure!(connected.json()? == &expected, "{}", connected.json()?);
    ensure!(library_configured(cx)?, "the connected library isn't served");
    let reader = sign_in(cx)?;
    library_reads(cx, &reader)?;
    empty_wall(cx)?;
    let setup = cx.client.get(As::Cookie(&owner), "/api/v2/admin/setup")?.expect(200)?;
    ensure!(setup.json()?["found"] == expected["found"], "{}", setup.json()?);
    cx.state.set("fresh reader", reader);
    Ok(())
}

fn replace(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    let post = |path: &str, body: Value| cx.client.post(As::Cookie(&owner), path, &body);
    let review = post(PREVIEW, configuration(&format!(" {}/ ", elsewhere(cx)), ADMIN))?.expect(200)?;
    let body = review.json()?;
    ensure!(
        body["origin"] == json!(elsewhere(cx)) && body["archived"]["readers"] == json!(1),
        "{body}"
    );
    let id = text(body, "reviewId")?;
    let activate = |key: &str| post(ACTIVATE, json!({"reviewId": id, "authKey": key}));
    refused(&activate(MOVED)?, 409, "source_review_target_changed")?;
    let done = activate(ADMIN)?.expect(200)?;
    ensure!(done.json()? == &json!({"generation": 2}), "{}", done.json()?);
    // Activating it again answers with the source it made.
    ensure!(activate(ADMIN)?.expect(200)?.json()? == &json!({"generation": 2}));
    // Everyone signed in through the old source is signed out.
    let old = cx.state.get("fresh reader").unwrap_or_default();
    refused(&cx.client.get(As::Cookie(&old), "/api/v2/me")?, 401, "sign_in_required")?;
    let libraries = cx
        .client
        .get(As::Cookie(&owner), "/api/v2/admin/libraries")?
        .expect(200)?;
    ensure!(
        libraries.json()?["libraries"][0]["location"] == json!(elsewhere(cx)),
        "{}",
        libraries.json()?
    );
    // The reader comes back through the new source, and the server serves it.
    let reader = sign_in(cx)?;
    library_reads(cx, &reader)?;
    empty_wall(cx)?;
    refused(
        &post(CONNECT, configuration(&cx.descriptor.kavita, ADMIN))?,
        409,
        "kavita_origin_already_bound",
    )
}
