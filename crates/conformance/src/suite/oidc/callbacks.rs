use anyhow::{Context as _, bail, ensure};
use reqwest::{Method, Url};
use serde_json::json;

use super::{
    BINDING, Cookie, Provider, READER_EMAIL, READER_GROUP, START, callback, logout, logout_post, no_store, pending,
    reader_cookie, reader_id, result, sign_in, start,
};
use crate::client::{As, Reply};
use crate::json::Lookup as _;
use crate::suite::{Context, coded};

pub(super) fn callbacks(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(p) = Provider::of(cx)? else { return Ok(()) };
    p.user(
        "conformance-reader",
        Some(READER_EMAIL),
        &[READER_GROUP],
        "conformance-reader-session-2",
    )?;
    let started = start(cx, &p, As::Nobody, false)?;
    let target = p.authorize(cx, &started)?;

    let mut forged = Url::parse(&format!("{}{target}", cx.client.origin))?;
    let pairs: Vec<(String, String)> = forged
        .query_pairs()
        .map(|(k, v)| {
            let v = if k == "state" { "A".repeat(43) } else { v.into_owned() };
            (k.into_owned(), v)
        })
        .collect();
    forged.query_pairs_mut().clear().extend_pairs(pairs);
    let forged = &forged.as_str()[cx.client.origin.len()..];
    let (outcome, reply) = callback(cx, forged, Some(&started.binding))?;
    ensure!(outcome == "oidc_state_invalid", "a forged state ended with {outcome}");
    ensure!(
        Cookie::of(&reply, "wordperch-reader").is_none(),
        "a forged state signed in"
    );
    ensure!(
        pending(cx, started.nonce()?)?.is_some(),
        "a forged state spent the real one"
    );

    let (outcome, reply) = callback(cx, &target, Some(&started.binding))?;
    ensure!(outcome == "signed_in", "the sign-in ended with {outcome}");
    let cookie = reader_cookie(&reply)?;
    let (outcome, reply) = callback(cx, &target, Some(&started.binding))?;
    ensure!(outcome == "oidc_state_invalid", "a replayed state ended with {outcome}");
    ensure!(
        Cookie::of(&reply, "wordperch-reader").is_none(),
        "a replayed state signed in"
    );

    let started = start(cx, &p, As::Nobody, false)?;
    let target = p.authorize(cx, &started)?;
    let (outcome, _) = callback(cx, &target, None)?;
    ensure!(
        outcome == "oidc_state_invalid",
        "a callback without the binding ended with {outcome}"
    );
    let (outcome, _) = callback(cx, &target, Some(&started.binding))?;
    ensure!(
        outcome == "oidc_state_invalid",
        "a state refused once worked after: {outcome}"
    );

    p.control("token-failure", &json!({"status": 503, "count": 1}))?;
    let (outcome, _) = sign_in(cx, &p, As::Nobody, false)?;
    ensure!(outcome == "oidc_code_rejected", "a refused code ended with {outcome}");
    p.control("expire", &json!({"id_tokens": true}))?;
    let expired = sign_in(cx, &p, As::Nobody, false);
    p.control("expire", &json!({"id_tokens": false}))?;
    let (outcome, _) = expired?;
    ensure!(
        outcome == "oidc_token_expired",
        "an expired ID token ended with {outcome}"
    );

    logout(
        cx,
        &p.logout_token(Some("conformance-reader"), None, "conformance-callbacks")?,
    )?;
    coded(&cx.client.get(As::Cookie(&cookie), "/api/v2/me")?, 401)?;
    Ok(())
}

pub(super) fn linking(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(p) = Provider::of(cx)? else { return Ok(()) };
    let reader = reader_id(cx)?;
    let refused = cx.client.get(As::Nobody, &format!("{START}?intent=link"))?;
    ensure!(result(&refused)? == "sign_in_required");
    ensure!(
        Cookie::of(&refused, BINDING).is_none(),
        "a refused start set the binding cookie"
    );

    p.user("conformance-reader-2", None, &[], "conformance-reader-2-session")?;
    let started = start(cx, &p, cx.reader(), true)?;
    let (_, principal, ..) = pending(cx, started.nonce()?)?.context("no pending link")?;
    ensure!(
        principal.as_deref() == Some(reader.as_str()),
        "the link is for {principal:?}"
    );
    let target = p.authorize(cx, &started)?;
    let (outcome, reply) = callback(cx, &target, Some(&started.binding))?;
    ensure!(outcome == "oidc_linked", "linking ended with {outcome}");
    ensure!(
        Cookie::of(&reply, "wordperch-reader").is_none() && Cookie::of(&reply, "wordperch-owner").is_none(),
        "linking signed someone in"
    );
    let mine = cx.client.get(cx.reader(), "/api/v2/me/sign-in")?.expect(200)?;
    ensure!(
        mine.json()?.at("linked").at("linkedAt").is_i64() && mine.json()?.at("linked").at("signedInAt").is_null(),
        "me/sign-in: {}",
        mine.json()?
    );
    let (outcome, reply) = sign_in(cx, &p, As::Nobody, false)?;
    ensure!(
        outcome == "signed_in",
        "the linked account's sign-in ended with {outcome}"
    );
    let cookie = reader_cookie(&reply)?;
    logout(
        cx,
        &p.logout_token(None, Some("conformance-reader-2-session"), "conformance-linking")?,
    )?;
    coded(&cx.client.get(As::Cookie(&cookie), "/api/v2/me")?, 401)?;

    let elsewhere = cx.client.send(
        Method::DELETE,
        cx.reader(),
        "/api/v2/me/sign-in/oidc",
        None,
        &[("Origin", "https://elsewhere.example")],
    )?;
    coded(&elsewhere, 403)?;
    let unlinked = cx.client.delete(cx.reader(), "/api/v2/me/sign-in/oidc")?.expect(204)?;
    no_store(&unlinked)?;
    let mine = cx.client.get(cx.reader(), "/api/v2/me/sign-in")?.expect(200)?;
    ensure!(mine.json()?.at("linked").is_null(), "still linked: {}", mine.json()?);
    let (outcome, _) = sign_in(cx, &p, As::Nobody, false)?;
    ensure!(
        outcome == "oidc_not_linked",
        "an unlinked account's sign-in ended with {outcome}"
    );

    let cleared = cx
        .client
        .put(
            As::Cookie(&cx.owner_cookie()),
            &format!("/api/v2/admin/readers/{reader}/sign-in"),
            &json!({"email": null}),
        )?
        .expect(200)?;
    ensure!(cleared.json()?.at("signInEmail").is_null() && cleared.json()?.at("oidcLinked") == false);
    cx.client
        .put(
            As::Cookie(&cx.owner_cookie()),
            "/api/v2/admin/sign-in/groups",
            &json!([]),
        )?
        .expect(200)?;
    Ok(())
}

pub(super) fn back_channel(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(p) = Provider::of(cx)? else { return Ok(()) };
    let owner_cookie = |reply: &Reply| -> anyhow::Result<String> {
        let cookie = Cookie::of(reply, "wordperch-owner").context("no owner cookie")?;
        Ok(format!("wordperch-owner={}", cookie.token()?))
    };
    p.user(
        "conformance-owner",
        None,
        &[p.oidc.admin_group.as_str()],
        "conformance-owner-session-2",
    )?;
    let (outcome, reply) = sign_in(cx, &p, As::Nobody, false)?;
    ensure!(outcome == "owner_signed_in", "the sign-in ended with {outcome}");
    let first = owner_cookie(&reply)?;
    let token = p.logout_token(Some("conformance-owner"), None, "conformance-back-channel-1")?;
    logout(cx, &token)?;
    coded(&cx.client.get(As::Cookie(&first), "/api/v2/admin/sign-in")?, 403)?;

    let (outcome, reply) = sign_in(cx, &p, As::Nobody, false)?;
    ensure!(outcome == "owner_signed_in", "signing in again ended with {outcome}");
    let second = owner_cookie(&reply)?;
    logout(cx, &token)?;
    cx.client
        .get(As::Cookie(&second), "/api/v2/admin/sign-in")?
        .expect(200)?;

    let form = "application/x-www-form-urlencoded";
    let json_body = logout_post(cx, "application/json", json!({"logout_token": token}).to_string())?;
    ensure!(coded(&json_body, 415)? == "expected_form");
    let oversized = logout_post(cx, form, format!("logout_token={}", "a".repeat(40_000)))?;
    ensure!(coded(&oversized, 413)? == "request_too_large");
    ensure!(coded(&logout_post(cx, form, "token=nothing".into())?, 400)? == "invalid_request");
    let fresh = p.logout_token(Some("conformance-owner"), None, "conformance-back-channel-2")?;
    let Some((signed, signature)) = fresh.rsplit_once('.') else {
        bail!("not a JWT: {fresh}")
    };
    let flipped = if signature.starts_with('A') { "B" } else { "A" };
    let tampered = format!("{signed}.{flipped}{}", &signature[1..]);
    ensure!(
        coded(&logout_post(cx, form, format!("logout_token={tampered}"))?, 400)? == "invalid_request",
        "a tampered token was accepted"
    );
    cx.client
        .get(As::Cookie(&second), "/api/v2/admin/sign-in")?
        .expect(200)?;

    logout(cx, &fresh)?;
    coded(&cx.client.get(As::Cookie(&second), "/api/v2/admin/sign-in")?, 403)?;
    Ok(())
}
