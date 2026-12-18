//! The owner's readers: Admin's overview, the readers list, a reader's permissions page and the owner's changes to
//! it, the email a reader signs in with at the provider, and unlinking their provider account. Every refusal is
//! asked in the order the server checks: the `Origin` (or the owner's key), the owner, the reader's ID, the body,
//! then whether the reader is known. The scenarios leave the reader as they found them, with everything allowed.

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::{Context, Scenario, coded, refused, text};
use crate::client::{As, Payload, Reply};

const OVERVIEW: &str = "/api/v2/admin/overview";
/// A well-formed reader ID no install has.
const UNKNOWN: &str = "5ef05d00-0000-4000-8000-000000000000";
const ELSEWHERE: (&str, &str) = ("Origin", "https://elsewhere.example");

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "admin: the owner's overview and readers",
            run: overview,
        },
        Scenario {
            name: "admin: a reader's permissions, refused in order",
            run: permissions,
        },
        Scenario {
            name: "admin: the email a reader signs in with",
            run: sign_in_email,
        },
    ]
}

/// Admin's overview while a plugin waits for the owner's approval (`suite::plugins`): it counts the plugins the server
/// runs, that one among those waiting.
pub(super) fn counts_waiting_plugin(cx: &Context<'_>) -> anyhow::Result<()> {
    let cookie = cx.owner_cookie();
    let page = cx.client.get(As::Cookie(&cookie), OVERVIEW)?.expect(200)?;
    let body = page.json()?;
    ensure!(
        body["plugins"].as_i64().is_some_and(|n| n >= 1) && body["pluginsWaiting"].as_i64().is_some_and(|n| n >= 1),
        "overview: {body}"
    );
    Ok(())
}

fn reader_id(cx: &Context<'_>) -> anyhow::Result<String> {
    text(cx.client.get(cx.reader(), "/api/v2/me")?.expect(200)?.json()?, "id")
}

fn overview(cx: &Context<'_>) -> anyhow::Result<()> {
    let cookie = cx.owner_cookie();
    let owner = As::Cookie(&cookie);
    let page = cx.client.get(owner, OVERVIEW)?.expect(200)?;
    let body = page.json()?;
    ensure!(
        body["readers"].as_i64().is_some_and(|n| n >= 1) && body["health"].is_object(),
        "overview: {body}"
    );
    refused(&cx.client.get(cx.reader(), OVERVIEW)?, 403, "owner_required")?;
    refused(&cx.client.get(As::Nobody, OVERVIEW)?, 403, "owner_required")?;
    let readers = cx.client.get(owner, "/api/v2/admin/readers")?.expect(200)?;
    let me = reader_id(cx)?;
    ensure!(
        readers.json()?["readers"]
            .as_array()
            .is_some_and(|all| all.iter().any(|r| r["id"] == me.as_str())),
        "the reader isn't listed: {}",
        readers.json()?
    );
    Ok(())
}

/// A request to one of a reader's pages, as the owner unless `who` says otherwise.
fn send(cx: &Context<'_>, method: Method, who: As<'_>, path: &str, body: Option<&Value>) -> anyhow::Result<Reply> {
    cx.client.send(method, who, path, body, &[])
}

fn permissions(cx: &Context<'_>) -> anyhow::Result<()> {
    let cookie = cx.owner_cookie();
    let owner = As::Cookie(&cookie);
    let reader = reader_id(cx)?;
    let page = format!("/api/v2/admin/readers/{reader}/permissions");
    let page_of = |id: &str| format!("/api/v2/admin/readers/{id}/permissions");
    let read = cx.client.get(owner, &page)?.expect(200)?;
    ensure!(text(read.json()?, "reader")? == reader, "page: {}", read.json()?);
    refused(&cx.client.get(cx.reader(), &page)?, 403, "owner_required")?;
    refused(
        &cx.client.get(owner, &page_of("not-a-reader"))?,
        404,
        "provider_reader_not_found",
    )?;
    refused(
        &cx.client.get(owner, &page_of(UNKNOWN))?,
        404,
        "provider_reader_not_found",
    )?;

    let narrow = json!({"libraries": [1, "2", "Shelf"], "download": false, "dailyRequests": 5, "monthlyRequests": 50});
    let elsewhere = cx.client.send(Method::PUT, owner, &page, Some(&narrow), &[ELSEWHERE])?;
    refused(&elsewhere, 403, "untrusted_origin")?;
    refused(
        &send(cx, Method::PUT, cx.reader(), &page, Some(&narrow))?,
        403,
        "owner_required",
    )?;
    refused(
        &send(cx, Method::PUT, owner, &page_of("not-a-reader"), Some(&narrow))?,
        404,
        "provider_reader_not_found",
    )?;
    let plain = cx
        .client
        .send_payload(Method::PUT, owner, &page, Payload::Raw("text/plain", b"{}"), &[])?;
    coded(&plain, 415)?;
    let large = format!("{{\"libraries\": [\"{}\"]}}", "a".repeat(17_000));
    let large = cx.client.send_payload(
        Method::PUT,
        owner,
        &page,
        Payload::Raw("application/json", large.as_bytes()),
        &[],
    )?;
    coded(&large, 413)?;
    for invalid in [
        json!({"dailyRequests": 0}),
        json!({"monthlyRequests": 100_001}),
        json!({"dailyRequests": 9, "monthlyRequests": 8}),
        json!({"libraries": [""]}),
        json!({"libraries": ["a\u{1}b"]}),
        json!({"libraries": ["x".repeat(276)]}),
    ] {
        let reply = send(cx, Method::PUT, owner, &page, Some(&invalid))?;
        refused(&reply, 422, "invalid_permissions").with_context(|| format!("{invalid}"))?;
    }
    refused(
        &send(cx, Method::PUT, owner, &page_of(UNKNOWN), Some(&narrow))?,
        404,
        "provider_reader_not_found",
    )?;

    let changed = send(cx, Method::PUT, owner, &page, Some(&narrow))?.expect(200)?;
    let body = changed.json()?;
    ensure!(
        body["setBy"] == "owner"
            && body["permissions"]["libraries"] == json!([1, 2, "Shelf"])
            && body["permissions"]["download"] == false
            && body["permissions"]["dailyRequests"] == 5,
        "the owner's choice: {body}"
    );
    // Back to the groups: the limits stay, the rest is allowed while no group is mapped.
    refused(
        &send(cx, Method::DELETE, cx.reader(), &page, None)?,
        403,
        "owner_required",
    )?;
    refused(
        &send(cx, Method::DELETE, owner, &page_of(UNKNOWN), None)?,
        404,
        "provider_reader_not_found",
    )?;
    let groups = send(cx, Method::DELETE, owner, &page, None)?.expect(200)?;
    let body = groups.json()?;
    ensure!(
        body["setBy"] == "groups"
            && body["permissions"]["libraries"].is_null()
            && body["permissions"]["download"] == true
            && body["permissions"]["monthlyRequests"] == 50,
        "handed back to the groups: {body}"
    );
    send(cx, Method::PUT, owner, &page, Some(&json!({})))?.expect(200)?;
    let cleared = send(cx, Method::DELETE, owner, &page, None)?.expect(200)?;
    ensure!(cleared.json()?["permissions"]["dailyRequests"].is_null());
    Ok(())
}

fn sign_in_email(cx: &Context<'_>) -> anyhow::Result<()> {
    let cookie = cx.owner_cookie();
    let owner = As::Cookie(&cookie);
    let reader = reader_id(cx)?;
    let page = format!("/api/v2/admin/readers/{reader}/sign-in");
    let named = json!({"email": "  Reader.Five@Example.TEST "});
    let elsewhere = cx.client.send(Method::PUT, owner, &page, Some(&named), &[ELSEWHERE])?;
    refused(&elsewhere, 403, "untrusted_origin")?;
    refused(
        &send(cx, Method::PUT, cx.reader(), &page, Some(&named))?,
        403,
        "owner_required",
    )?;
    refused(
        &send(
            cx,
            Method::PUT,
            owner,
            "/api/v2/admin/readers/nobody/sign-in",
            Some(&named),
        )?,
        404,
        "provider_reader_not_found",
    )?;
    let plain = cx
        .client
        .send_payload(Method::PUT, owner, &page, Payload::Raw("text/plain", b"{}"), &[])?;
    coded(&plain, 415)?;
    for invalid in ["not-an-email", "two@@example.test", "a@b"] {
        let reply = send(cx, Method::PUT, owner, &page, Some(&json!({ "email": invalid })))?;
        refused(&reply, 422, "invalid_email").with_context(|| invalid.to_owned())?;
    }
    refused(
        &send(
            cx,
            Method::PUT,
            owner,
            &format!("/api/v2/admin/readers/{UNKNOWN}/sign-in"),
            Some(&named),
        )?,
        404,
        "provider_reader_not_found",
    )?;
    let set = send(cx, Method::PUT, owner, &page, Some(&named))?.expect(200)?;
    let email = set.json()?["signInEmail"].clone();
    ensure!(email.is_string(), "no email kept: {}", set.json()?);

    // Another reader can't have the same email.
    if let Some(other) = cx.state.get("other") {
        let other = text(
            cx.client.get(As::Cookie(&other), "/api/v2/me")?.expect(200)?.json()?,
            "id",
        )?;
        let theirs = format!("/api/v2/admin/readers/{other}/sign-in");
        let taken = send(cx, Method::PUT, owner, &theirs, Some(&json!({ "email": email })))?;
        refused(&taken, 409, "email_in_use")?;
    }

    // Unlinking a reader with no provider account changes nothing, and is refused like the rest.
    let unlink = format!("/api/v2/admin/readers/{reader}/sign-in/oidc");
    refused(
        &cx.client.send(Method::DELETE, owner, &unlink, None, &[ELSEWHERE])?,
        403,
        "untrusted_origin",
    )?;
    refused(
        &send(cx, Method::DELETE, cx.reader(), &unlink, None)?,
        403,
        "owner_required",
    )?;
    refused(
        &send(
            cx,
            Method::DELETE,
            owner,
            &format!("/api/v2/admin/readers/{UNKNOWN}/sign-in/oidc"),
            None,
        )?,
        404,
        "provider_reader_not_found",
    )?;
    let unlinked = send(cx, Method::DELETE, owner, &unlink, None)?.expect(200)?;
    ensure!(unlinked.json()?["oidcLinked"] == false, "{}", unlinked.json()?);

    // A blank email clears it, as does none at all.
    let blank = send(cx, Method::PUT, owner, &page, Some(&json!({"email": "   "})))?.expect(200)?;
    ensure!(blank.json()?["signInEmail"].is_null(), "{}", blank.json()?);
    send(cx, Method::PUT, owner, &page, Some(&named))?.expect(200)?;
    let none = send(cx, Method::PUT, owner, &page, Some(&json!({})))?.expect(200)?;
    ensure!(none.json()?["signInEmail"].is_null(), "{}", none.json()?);
    Ok(())
}
