use anyhow::{Context as _, ensure};
use serde_json::json;

use super::{
    Cookie, Provider, READER_EMAIL, READER_GROUP, START, callback, logout, now, pending, reader_cookie, reader_id,
    sign_in, start,
};
use crate::client::As;
use crate::json::Lookup as _;
use crate::suite::{Context, coded, text};

pub(super) fn email_link(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(p) = Provider::of(cx)? else { return Ok(()) };
    let reader = reader_id(cx)?;
    ensure!(coded(&cx.client.get(As::Nobody, &format!("{START}?intent=elsewhere"))?, 400)? == "invalid_oidc_intent");
    let named = cx
        .client
        .put(
            As::Cookie(&cx.owner_cookie()),
            &format!("/api/v2/admin/readers/{reader}/sign-in"),
            &json!({"email": READER_EMAIL}),
        )?
        .expect(200)?;
    ensure!(named.json()?.at("signInEmail") == READER_EMAIL);

    p.user(
        "conformance-reader",
        Some(&READER_EMAIL.to_uppercase()),
        &[READER_GROUP],
        "conformance-reader-session-1",
    )?;
    let started = start(cx, &p, As::Nobody, false)?;
    let nonce = started.nonce()?;
    let (verifier, principal, expires, state, binding) =
        pending(cx, nonce)?.context("start wrote no pending sign-in")?;
    ensure!(
        verifier.len() == 43 && principal.is_none(),
        "pending: {verifier} {principal:?}"
    );
    ensure!(
        (now() + 590..=now() + 610).contains(&expires),
        "the pending sign-in expires at {expires}"
    );
    ensure!(
        state == 32 && binding == 32,
        "only SHA-256 verifiers are kept: {state} {binding}"
    );
    let target = p.authorize(cx, &started)?;
    let (outcome, reply) = callback(cx, &target, Some(&started.binding))?;
    ensure!(outcome == "signed_in", "the sign-in ended with {outcome}");
    ensure!(pending(cx, nonce)?.is_none(), "the pending sign-in stayed");
    ensure!(
        Cookie::of(&reply, "wordperch-owner").is_none(),
        "a reader was made the owner"
    );
    let cookie = reader_cookie(&reply)?;

    let me = cx.client.get(As::Cookie(&cookie), "/api/v2/me")?.expect(200)?;
    ensure!(text(me.json()?, "id")? == reader, "the provider signed in someone else");
    let mine = cx.client.get(As::Cookie(&cookie), "/api/v2/me/sign-in")?.expect(200)?;
    let linked = mine.json()?.at("linked");
    ensure!(
        linked.at("linkedAt").is_i64() && linked.at("signedInAt").is_i64(),
        "not linked: {}",
        mine.json()?
    );
    let page = cx
        .client
        .get(
            As::Cookie(&cx.owner_cookie()),
            &format!("/api/v2/admin/readers/{reader}/permissions"),
        )?
        .expect(200)?;
    let page = page.json()?;
    ensure!(
        page.at("setBy") == "groups" && *page.at("groups") == json!([READER_GROUP]) && page.at("oidcLinked") == true,
        "permissions page: {page}"
    );
    ensure!(
        page.at("permissions").at("download") == false,
        "the group's permissions weren't applied: {page}"
    );

    logout(
        cx,
        &p.logout_token(Some("conformance-reader"), None, "conformance-email-link")?,
    )?;
    coded(&cx.client.get(As::Cookie(&cookie), "/api/v2/me")?, 401)?;
    cx.client.get(cx.reader(), "/api/v2/me")?.expect(200)?;
    Ok(())
}

pub(super) fn owner_group(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(p) = Provider::of(cx)? else { return Ok(()) };
    let sid = "conformance-owner-session-1";
    p.user(
        "conformance-owner",
        Some("conformance-owner@example.test"),
        &[p.oidc.admin_group.as_str(), "someone-else"],
        sid,
    )?;
    let (outcome, reply) = sign_in(cx, &p, As::Nobody, false)?;
    ensure!(outcome == "owner_signed_in", "the sign-in ended with {outcome}");
    ensure!(
        Cookie::of(&reply, "wordperch-reader").is_none(),
        "an unlinked account got a reader session"
    );
    let cookie = Cookie::of(&reply, "wordperch-owner").context("no owner cookie")?;
    cookie.has(
        "wordperch-owner",
        &["Max-Age=28800", "Path=/", "HttpOnly", "SameSite=Strict"],
    )?;
    let owner = format!("wordperch-owner={}", cookie.token()?);
    let me = cx.client.get(As::Cookie(&owner), "/api/v2/me")?.expect(200)?;
    ensure!(me.json()?.at("role") == "instance_administrator", "me: {}", me.json()?);
    cx.client
        .get(As::Cookie(&owner), "/api/v2/admin/sign-in")?
        .expect(200)?;

    logout(cx, &p.logout_token(None, Some(sid), "conformance-owner-group")?)?;
    coded(&cx.client.get(As::Cookie(&owner), "/api/v2/admin/sign-in")?, 403)?;
    cx.client
        .get(As::Cookie(&cx.owner_cookie()), "/api/v2/admin/sign-in")?
        .expect(200)?;
    Ok(())
}
