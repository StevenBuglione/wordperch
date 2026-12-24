use anyhow::ensure;
use reqwest::Method;
use serde_json::{Value, json};

use super::accounts::{ENROLL, INVITE, PASSPHRASE, SIGN_IN, credentials, enrollment};
use super::{Context, Scenario, cookie, refused, text};
use crate::client::{As, NO_ORIGIN, Payload};
use crate::json::Lookup as _;

const SETUP: &str = "/api/v2/admin/setup";

const INVITATION_LIMIT: usize = 20;

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "signing in with a WordPerch account",
            run: password,
        },
        Scenario {
            name: "a removed way to sign in asks for a newer app",
            run: retired,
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
    let session = cx.sign_in("reader")?;
    let me = cx.client.get(As::Cookie(&session), "/api/v2/me")?.expect(200)?;
    ensure!(
        me.json()?.at("id") == cx.client.get(cx.reader(), "/api/v2/me")?.expect(200)?.json()?.at("id"),
        "a password sign-in reached another reader"
    );
    ensure!(
        me.json()?.at("username") == "reader" && me.json()?.at("finishAccount").is_null(),
        "a finished account is asked to finish: {}",
        me.json()?
    );
    cx.pace("reader-sign-in", 6)?;
    for (username, password) in [("reader", "not the password at all"), ("nobody-here", PASSPHRASE)] {
        refused(
            &cx.client.post(
                As::Nobody,
                SIGN_IN,
                &json!({"username": username, "password": password}),
            )?,
            401,
            "invalid_account_credentials",
        )?;
    }
    let kavita = cx.descriptor.account("reader")?;
    refused(
        &cx.client.post(
            As::Nobody,
            SIGN_IN,
            &json!({"username": kavita.username, "password": kavita.password}),
        )?,
        401,
        "invalid_account_credentials",
    )?;
    let body = credentials("reader").to_string();
    refused(
        &cx.client.post_raw(As::Nobody, SIGN_IN, "text/plain", body.as_bytes())?,
        415,
        "expected_json",
    )?;
    refused(
        &cx.client.send(
            Method::POST,
            As::Nobody,
            SIGN_IN,
            Some(&credentials("reader")),
            &[NO_ORIGIN],
        )?,
        403,
        "untrusted_origin",
    )?;
    let large = json!({"username": "reader", "password": "x".repeat(9_000)});
    refused(&cx.client.post(As::Nobody, SIGN_IN, &large)?, 413, "request_too_large")?;
    cx.client
        .send(Method::POST, As::Cookie(&session), "/api/v2/auth/logout", None, &[])?
        .expect(204)?;
    Ok(())
}

fn retired(cx: &Context<'_>) -> anyhow::Result<()> {
    let reader = cx.descriptor.account("reader")?;
    let owner = cx.owner_cookie();
    let id = text(cx.client.get(cx.reader(), "/api/v2/me")?.expect(200)?.json()?, "id")?;
    for (method, target, who, body) in [
        (
            Method::POST,
            "/api/v2/auth/kavita".to_owned(),
            As::Nobody,
            json!({"key": reader.key}),
        ),
        (
            Method::POST,
            "/api/v2/auth/kavita".to_owned(),
            As::Cookie(&owner),
            json!({"username": reader.username, "password": reader.password}),
        ),
        (
            Method::POST,
            "/api/v2/admin/reader-invitations".to_owned(),
            As::Cookie(&owner),
            json!({"upstreamName": "other"}),
        ),
        (
            Method::PUT,
            "/api/v2/admin/sign-in/password".to_owned(),
            As::Cookie(&owner),
            json!({"on": false}),
        ),
        (
            Method::PUT,
            format!("/api/v2/admin/readers/{id}/sign-in"),
            As::Cookie(&owner),
            json!({"email": "reader@example.test"}),
        ),
    ] {
        let reply = cx
            .client
            .unlisted_payload(method, who, &target, Payload::Json(&body), &[])?;
        let told = if target == "/api/v2/auth/kavita" {
            "not_in_this_app"
        } else {
            "app_update_required"
        };
        refused(&reply, 410, told)?;
        ensure!(
            reply.header_values("set-cookie").is_empty(),
            "{target} signed someone in"
        );
    }
    Ok(())
}

fn invitation_refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    let named = json!({"username": "other"});
    for username in ["ab", "two words", ""] {
        refused(
            &cx.client
                .post(As::Cookie(&owner), INVITE, &json!({ "username": username }))?,
            422,
            "invalid_account_name",
        )?;
    }
    refused(
        &cx.client
            .post(As::Cookie(&owner), INVITE, &json!({"username": "reader"}))?,
        409,
        "account_exists",
    )?;
    for who in [As::Nobody, cx.reader()] {
        refused(&cx.client.post(who, INVITE, &named)?, 403, "owner_required")?;
    }
    refused(
        &cx.client
            .send(Method::POST, As::Cookie(&owner), INVITE, Some(&named), &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    refused(
        &cx.client
            .post_raw(As::Cookie(&owner), INVITE, "text/plain", named.to_string().as_bytes())?,
        415,
        "expected_json",
    )?;
    Ok(())
}

fn invitations(cx: &Context<'_>) -> anyhow::Result<()> {
    let other = cx.descriptor.account("other")?;
    let owner = cx.owner_cookie();
    invitation_refusals(cx)?;
    let someone_else = cx.invite(&owner, "someone-else")?;
    cx.pace("reader-sign-in", 5)?;
    let with = |username: &str, code: &str| cx.client.post(As::Nobody, ENROLL, &enrollment(username, code));
    refused(
        &with(&other.username, &someone_else)?,
        403,
        "invitation_invalid_or_expired",
    )?;
    if let Some(expired) = &cx.descriptor.expired_invitation {
        refused(&with("lapsed", expired)?, 403, "invitation_invalid_or_expired")?;
    }
    refused(
        &with(&other.username, &"A".repeat(43))?,
        403,
        "invitation_invalid_or_expired",
    )?;
    let code = cx.invite(&owner, &other.username)?;
    let admitted = with(&other.username, &code)?.expect(200)?;
    ensure!(
        text(admitted.json()?, "recoveryCode")?.len() == 43,
        "no recovery code: {}",
        admitted.json()?
    );
    let session = cookie(&admitted, "wordperch-reader")?;
    refused(&with(&other.username, &code)?, 403, "invitation_invalid_or_expired")?;
    let me = cx.client.get(As::Cookie(&session), "/api/v2/me")?.expect(200)?;
    ensure!(
        *me.json()?.at("name") == Value::String(other.username.clone()) && me.json()?.at("libraryAvailable") == false,
        "admitted {}",
        me.json()?
    );
    let taken = cx.descriptor.account("reader")?;
    refused(
        &cx.client.put(
            As::Cookie(&session),
            "/api/v2/me/credentials/library/kavita",
            &json!({"secret": taken.key}),
        )?,
        409,
        "library_account_in_use",
    )?;
    cx.connect(&session, &other.key)?;
    let me = cx.client.get(As::Cookie(&session), "/api/v2/me")?.expect(200)?;
    ensure!(
        me.json()?.at("libraryAvailable") != false,
        "the library didn't connect: {}",
        me.json()?
    );
    cx.state.set("other", session);
    Ok(())
}

fn invitation_limit(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    for n in 1..INVITATION_LIMIT {
        cx.invite(&owner, &format!("guest-{n:02}"))?;
    }
    refused(
        &cx.client
            .post(As::Cookie(&owner), INVITE, &json!({"username": "one-too-many"}))?,
        409,
        "invitation_limit",
    )?;
    cx.invite(&owner, "someone-else")?;
    Ok(())
}

fn setup(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    let progress = cx.client.get(As::Cookie(&owner), SETUP)?.expect(200)?;
    ensure!(
        progress.json()?.at("invitations").as_u64() >= Some(1),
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
    let preview = changed
        .json()?
        .at("steps")
        .as_array()
        .and_then(|steps| steps.iter().find(|s| s.at("id") == "preview"))
        .cloned();
    ensure!(
        preview.is_some_and(|s| s.at("state") == "done"),
        "preview isn't done: {}",
        changed.json()?
    );
    cx.client
        .post(As::Cookie(&owner), SETUP, &json!({"action": "dismiss"}))?
        .expect(200)?;
    cx.client.get(As::Cookie(&owner), SETUP)?.expect(200)?;
    Ok(())
}
