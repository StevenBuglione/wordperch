//! Signing in with a Kavita account (its key, or its username and password through Kavita's login), and admitting a
//! new reader with the owner's invitation. Then the owner's setup checklist, which counts readers and invitations.

use anyhow::ensure;
use reqwest::Method;
use serde_json::{Value, json};

use super::{Context, Scenario, cookie, refused, text};
use crate::client::{As, NO_ORIGIN};

const SIGN_IN: &str = "/api/v2/auth/kavita";
const INVITE: &str = "/api/v2/admin/reader-invitations";
const SETUP: &str = "/api/v2/admin/setup";

/// How many invitations may be outstanding for other accounts.
const INVITATION_LIMIT: usize = 20;

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "signing in with a Kavita password",
            run: password,
        },
        Scenario {
            name: "invitations admit a new reader",
            run: invitations,
        },
        Scenario {
            name: "invitations are limited",
            run: invitation_limit,
        },
        Scenario {
            name: "the owner's setup checklist",
            run: setup,
        },
    ]
}

fn password(cx: &Context<'_>) -> anyhow::Result<()> {
    let reader = cx.descriptor.account("reader")?;
    cx.pace("reader-sign-in", 6)?;
    let signed = cx
        .client
        .post(
            As::Nobody,
            SIGN_IN,
            &json!({"username": reader.username, "password": reader.password}),
        )?
        .expect(200)?;
    let session = cookie(&signed, "wordperch-reader")?;
    let me = cx.client.get(As::Cookie(&session), "/api/v2/me")?.expect(200)?;
    ensure!(
        me.json()?["id"] == cx.client.get(cx.reader(), "/api/v2/me")?.expect(200)?.json()?["id"],
        "a password sign-in reached another reader"
    );
    refused(
        &cx.client.post(
            As::Nobody,
            SIGN_IN,
            &json!({"username": reader.username, "password": "not the password"}),
        )?,
        401,
        "upstream_credentials_rejected",
    )?;
    refused(
        &cx.client.post(
            As::Nobody,
            SIGN_IN,
            &json!({"username": "u".repeat(129), "password": reader.password}),
        )?,
        422,
        "invalid_credentials_format",
    )?;
    refused(
        &cx.client
            .post(As::Nobody, SIGN_IN, &json!({"key": reader.key, "invitation": "bad"}))?,
        422,
        "invalid_invitation_format",
    )?;
    let body = json!({"key": reader.key}).to_string();
    refused(
        &cx.client.post_raw(As::Nobody, SIGN_IN, "text/plain", body.as_bytes())?,
        415,
        "expected_json",
    )?;
    let large = json!({"key": reader.key, "username": "x".repeat(600)});
    refused(&cx.client.post(As::Nobody, SIGN_IN, &large)?, 413, "request_too_large")?;
    // The extra session ends here, so later scenarios see one session per reader as before.
    cx.client
        .send(Method::POST, As::Cookie(&session), "/api/v2/auth/logout", None, &[])?
        .expect(204)?;
    Ok(())
}

fn invite(cx: &Context<'_>, name: &str) -> anyhow::Result<String> {
    let owner = cx.owner_cookie();
    let reply = cx
        .client
        .post(As::Cookie(&owner), INVITE, &json!({"upstreamName": name}))?
        .expect(201)?;
    text(reply.json()?, "code")
}

fn invitations(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    let other = cx.descriptor.account("other")?;
    let closed = cx.descriptor.reader_admission == "closed";
    // The body is read before the owner is checked.
    refused(
        &cx.client.post_raw(As::Nobody, INVITE, "application/json", b"{")?,
        422,
        "invalid_reader_name",
    )?;
    refused(
        &cx.client.post(As::Nobody, INVITE, &json!({"upstreamName": " "}))?,
        422,
        "invalid_reader_name",
    )?;
    refused(
        &cx.client.post(As::Nobody, INVITE, &json!({"upstreamName": "other"}))?,
        403,
        "owner_required",
    )?;
    refused(
        &cx.client.post(cx.reader(), INVITE, &json!({"upstreamName": "other"}))?,
        403,
        "owner_required",
    )?;
    refused(
        &cx.client.send(
            Method::POST,
            As::Cookie(&owner),
            INVITE,
            Some(&json!({"upstreamName": "other"})),
            &[NO_ORIGIN],
        )?,
        403,
        "untrusted_origin",
    )?;
    refused(
        &cx.client.post_raw(
            As::Cookie(&owner),
            INVITE,
            "text/plain",
            b"{\"upstreamName\":\"other\"}",
        )?,
        415,
        "expected_json",
    )?;
    let large = format!("{{\"upstreamName\":\"{}\"}}", "x".repeat(1100));
    refused(
        &cx.client
            .post_raw(As::Cookie(&owner), INVITE, "application/json", large.as_bytes())?,
        413,
        "request_too_large",
    )?;

    let someone_else = invite(cx, "someone-else")?;
    cx.pace("reader-sign-in", if closed { 6 } else { 5 })?;
    let with = |invitation: Option<&str>| {
        let mut body = json!({"key": other.key});
        if let Some(code) = invitation {
            body["invitation"] = Value::String(code.to_owned());
        }
        cx.client.post(As::Nobody, SIGN_IN, &body)
    };
    if closed {
        refused(&with(None)?, 403, "reader_admission_closed")?;
    }
    refused(&with(Some(&someone_else))?, 403, "invitation_for_another_account")?;
    if let Some(expired) = &cx.descriptor.expired_invitation {
        refused(&with(Some(expired))?, 403, "invitation_expired")?;
    }
    refused(
        &with(Some("AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"))?,
        403,
        "invitation_invalid_or_expired",
    )?;
    let code = invite(cx, &other.username)?;
    let admitted = cx
        .client
        .post(
            As::Nobody,
            SIGN_IN,
            &json!({"username": other.username, "password": other.password, "invitation": code}),
        )?
        .expect(200)?;
    ensure!(
        admitted.json()?["name"] == Value::String(other.username.clone()),
        "admitted {}",
        admitted.json()?
    );
    let session = cookie(&admitted, "wordperch-reader")?;
    cx.client.get(As::Cookie(&session), "/api/v2/me")?.expect(200)?;
    // An invitation admits once.
    refused(&with(Some(&code))?, 403, "invitation_invalid_or_expired")?;
    cx.state.set("other", session);
    Ok(())
}

fn invitation_limit(cx: &Context<'_>) -> anyhow::Result<()> {
    // `someone-else`'s invitation is still outstanding; the expired one doesn't count.
    for n in 1..INVITATION_LIMIT {
        invite(cx, &format!("guest-{n:02}"))?;
    }
    let owner = cx.owner_cookie();
    refused(
        &cx.client
            .post(As::Cookie(&owner), INVITE, &json!({"upstreamName": "one-too-many"}))?,
        409,
        "invitation_limit",
    )?;
    // Inviting an account again replaces its invitation, so it is never refused for the limit.
    invite(cx, "someone-else")?;
    Ok(())
}

fn setup(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    let progress = cx.client.get(As::Cookie(&owner), SETUP)?.expect(200)?;
    ensure!(
        progress.json()?["invitations"].as_u64() >= Some(1),
        "the checklist counts no invitation: {}",
        progress.json()?
    );
    refused(&cx.client.get(cx.reader(), SETUP)?, 403, "owner_required")?;
    refused(&cx.client.get(As::Nobody, SETUP)?, 403, "owner_required")?;
    let seen = json!({"step": "preview", "action": "done"});
    refused(
        &cx.client
            .send(Method::POST, As::Cookie(&owner), SETUP, Some(&seen), &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    refused(&cx.client.post(cx.reader(), SETUP, &seen)?, 403, "owner_required")?;
    refused(
        &cx.client
            .post_raw(As::Cookie(&owner), SETUP, "text/plain", seen.to_string().as_bytes())?,
        415,
        "expected_json",
    )?;
    for bad in [
        json!({"action": "bogus"}),
        json!({"step": "owner", "action": "skip"}),
        json!({"step": "library", "action": "done"}),
    ] {
        refused(
            &cx.client.post(As::Cookie(&owner), SETUP, &bad)?,
            422,
            "invalid_setup_change",
        )?;
    }
    let changed = cx.client.post(As::Cookie(&owner), SETUP, &seen)?.expect(200)?;
    let preview = changed.json()?["steps"]
        .as_array()
        .and_then(|steps| steps.iter().find(|s| s["id"] == "preview"))
        .cloned();
    ensure!(
        preview.is_some_and(|s| s["state"] == "done"),
        "preview isn't done: {}",
        changed.json()?
    );
    cx.client
        .post(As::Cookie(&owner), SETUP, &json!({"action": "dismiss"}))?
        .expect(200)?;
    cx.client.get(As::Cookie(&owner), SETUP)?.expect(200)?;
    Ok(())
}
