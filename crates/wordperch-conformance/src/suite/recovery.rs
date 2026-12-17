//! Claiming the installation: the claim route's refusals in their order, and recovering the owner with a code from
//! the server's own `admin recover`.
//!
//! The install is already claimed, so a claim can only recover. `serve.py` issued one recovery code per server
//! before it started; recovering ends every owner session, so the new owner cookie goes to [`super::State`].

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::json;

use super::{Context, Scenario, cookie, refused, text};
use crate::client::{As, NO_ORIGIN, Payload};

const CLAIM: &str = "/api/v2/setup/claim";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "claim refusals, in order",
            run: refusals,
        },
        Scenario {
            name: "recovering the owner ends their sessions",
            run: recover,
        },
    ]
}

/// A code in the right form that no server issued.
const WRONG: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

fn refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    let body = json!({"code": WRONG, "name": "Synthetic"});
    // The Origin comes first, before the body is even read.
    let elsewhere = cx.client.send(
        Method::POST,
        As::Nobody,
        CLAIM,
        Some(&body),
        &[("Origin", "https://elsewhere.example")],
    )?;
    refused(&elsewhere, 403, "untrusted_origin")?;
    let none = cx
        .client
        .send(Method::POST, As::Nobody, CLAIM, Some(&body), &[NO_ORIGIN])?;
    refused(&none, 403, "untrusted_origin")?;
    let plain = cx
        .client
        .post_raw(As::Nobody, CLAIM, "text/plain", body.to_string().as_bytes())?;
    refused(&plain, 415, "expected_json")?;
    let large = json!({"code": WRONG, "name": "x".repeat(2100)});
    refused(&cx.client.post(As::Nobody, CLAIM, &large)?, 413, "request_too_large")?;
    let broken = cx
        .client
        .post_raw(As::Nobody, CLAIM, "application/json", b"{\"code\":")?;
    refused(&broken, 400, "invalid_claim_request")?;
    let unknown = json!({"code": WRONG, "name": "Synthetic", "bogus": 1});
    refused(
        &cx.client.post(As::Nobody, CLAIM, &unknown)?,
        400,
        "invalid_claim_request",
    )?;
    for bad in [
        json!({"code": "short", "name": "Synthetic"}),
        json!({"code": WRONG, "name": " "}),
        json!({"code": WRONG, "name": "x".repeat(81)}),
        json!({"code": WRONG, "name": "Line\nbreak"}),
    ] {
        refused(&cx.client.post(As::Nobody, CLAIM, &bad)?, 422, "invalid_claim_request")?;
    }
    // A recovery code is outstanding, so a wrong one counts as an attempt.
    refused(
        &cx.client.post(As::Nobody, CLAIM, &body)?,
        401,
        "claim_invalid_or_expired",
    )?;
    Ok(())
}

fn recover(cx: &Context<'_>) -> anyhow::Result<()> {
    let code = cx
        .server
        .recovery_code
        .as_deref()
        .context("the descriptor has no recovery code for this server (run tests/integration/serve.py)")?;
    let previous = cx.owner_cookie();
    let status = cx.client.get(As::Nobody, "/api/v2/setup/status")?.expect(200)?;
    ensure!(
        text(status.json()?, "state")? == "owner_exists",
        "the install isn't claimed"
    );
    // The owner's name is kept: a recovery names no one new.
    let claimed = cx
        .client
        .send_payload(
            Method::POST,
            As::Nobody,
            CLAIM,
            Payload::Json(&json!({"code": code, "name": "Recovered"})),
            &[],
        )?
        .expect(201)?;
    ensure!(
        text(claimed.json()?, "state")? == "owner_ready",
        "recovery answered {}",
        claimed.json()?
    );
    let owner = cookie(&claimed, "wordperch-owner")?;
    refused(
        &cx.client.get(As::Cookie(&previous), "/api/v2/me")?,
        401,
        "sign_in_required",
    )?;
    refused(
        &cx.client.get(As::Cookie(&previous), "/api/v2/admin/readers")?,
        403,
        "owner_required",
    )?;
    let me = cx.client.get(As::Cookie(&owner), "/api/v2/me")?.expect(200)?;
    ensure!(
        me.json()? == &json!({"name": "Synthetic", "role": "instance_administrator"}),
        "the recovered owner is {}",
        me.json()?
    );
    cx.state.set("owner", owner);
    // The code is spent, and with no challenge left a claimed install has its owner.
    refused(
        &cx.client
            .post(As::Nobody, CLAIM, &json!({"code": code, "name": "Again"}))?,
        409,
        "owner_exists",
    )?;
    refused(
        &cx.client
            .post(As::Nobody, CLAIM, &json!({"code": WRONG, "name": "Synthetic"}))?,
        409,
        "owner_exists",
    )?;
    Ok(())
}
