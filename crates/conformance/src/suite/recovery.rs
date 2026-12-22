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

const WRONG: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

fn refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    let body = json!({"code": WRONG, "name": "Synthetic"});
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
        json!({"code": "short", "name": "Synthetic", "remember": true}),
        json!({"code": WRONG, "name": " "}),
        json!({"code": WRONG, "name": "x".repeat(81)}),
        json!({"code": WRONG, "name": "Line\nbreak"}),
    ] {
        refused(&cx.client.post(As::Nobody, CLAIM, &bad)?, 422, "invalid_claim_request")?;
    }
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
    let claimed = cx
        .client
        .send_payload(
            Method::POST,
            As::Nobody,
            CLAIM,
            Payload::Json(&json!({"code": code, "name": "Recovered", "remember": true})),
            &[],
        )?
        .expect(201)?;
    ensure!(
        text(claimed.json()?, "state")? == "owner_ready",
        "recovery answered {}",
        claimed.json()?
    );
    let owner = cookie(&claimed, "wordperch-owner")?;
    ensure!(
        claimed
            .header_values("set-cookie")
            .iter()
            .any(|c| c.starts_with("wordperch-owner=") && c.contains("Max-Age=2592000")),
        "a remembered owner session lasts thirty days"
    );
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
