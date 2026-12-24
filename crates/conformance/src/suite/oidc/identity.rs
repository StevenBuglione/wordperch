use anyhow::{Context as _, ensure};
use serde_json::json;

use super::{
    Cookie, Provider, READER_EMAIL, READER_GROUP, START, callback, link, logout, nobody_signed_in, now, pending,
    reader_cookie, reader_id, sign_in, start,
};
use crate::client::As;
use crate::json::Lookup as _;
use crate::suite::{Context, coded, text};

pub(super) fn only_linked(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(p) = Provider::of(cx)? else { return Ok(()) };
    let reader = reader_id(cx)?;
    ensure!(coded(&cx.client.get(As::Nobody, &format!("{START}?intent=elsewhere"))?, 400)? == "invalid_oidc_intent");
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
    ensure!(
        outcome == "oidc_not_linked",
        "an identity nobody linked ended with {outcome}"
    );
    nobody_signed_in(&reply)?;
    ensure!(pending(cx, nonce)?.is_none(), "the pending sign-in stayed");

    link(cx, &p)?;
    let (outcome, reply) = sign_in(cx, &p, As::Nobody, false)?;
    ensure!(outcome == "signed_in", "the sign-in ended with {outcome}");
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

pub(super) fn administrators(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(p) = Provider::of(cx)? else { return Ok(()) };
    let administrator = |sub: &str, sid: &str| {
        p.user(
            sub,
            Some("conformance-owner@example.test"),
            &[p.oidc.admin_group.as_str(), "someone-else"],
            sid,
        )
    };
    administrator("conformance-owner", "conformance-owner-session-1")?;
    let (outcome, reply) = sign_in(cx, &p, As::Nobody, false)?;
    ensure!(outcome == "oidc_not_linked", "the sign-in ended with {outcome}");
    nobody_signed_in(&reply)?;

    administrator("conformance-reader", "conformance-owner-session-2")?;
    let (outcome, reply) = sign_in(cx, &p, As::Nobody, false)?;
    ensure!(outcome == "signed_in", "the linked sign-in ended with {outcome}");
    ensure!(
        Cookie::of(&reply, "wordperch-owner").is_none(),
        "an administrator's identity opened the server"
    );
    let reader = reader_cookie(&reply)?;
    let me = cx.client.get(As::Cookie(&reader), "/api/v2/me")?.expect(200)?;
    ensure!(me.json()?.at("role") == "reader", "me: {}", me.json()?);
    coded(&cx.client.get(As::Cookie(&reader), "/api/v2/admin/sign-in")?, 403)?;

    let ended = p.logout_token(None, Some("conformance-owner-session-2"), "conformance-administrators")?;
    logout(cx, &ended)?;
    coded(&cx.client.get(As::Cookie(&reader), "/api/v2/me")?, 401)?;
    Ok(())
}
