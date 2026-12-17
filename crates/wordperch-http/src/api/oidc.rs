//! Signing in through the owner's identity provider (Kotlin `auth/SignInRoutes.kt`): the browser's round trip
//! (`GET /api/v2/auth/oidc/start` and `/callback`), the provider's back-channel logout, and the one-minute round
//! that asks the provider whether each sign-in still stands (Kotlin `ProviderSessions.round`).
//!
//! The round runs here only, never in Kotlin as well: a rotated refresh token spent twice reads as the provider
//! refusing it, which would sign people out. The supervisor starts Kotlin with `WORDPERCH_KOTLIN_OFF=provider-sessions`
//! whenever these routes are Rust's.

use std::sync::{Arc, Weak};
use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use wordperch_accounts::oidc::{Client, Refresh};
use wordperch_accounts::{Error, oidc_sign_in, owner, provider_sessions, reader, token_shaped};
use wordperch_crypto::aad;
use wordperch_domain::kotlin;

use super::Api;
use super::sign_in::{OWNER_COOKIE, READER_COOKIE, api_key_cookie};
use super::support::{Cookie, cookie, error, failure, private, query};

const BINDING: &str = "wordperch-oidc";
const LOGOUT_BODY_BYTES: usize = 32_768;

fn binding_path(api: &Api) -> String {
    format!("{}/api/v2/auth/oidc", api.base)
}

/// Ends a browser sign-in on the reader app with a short result code, never a token (Kotlin's `finish`).
fn finish(api: &Api, result: &str, cookies: &[HeaderValue]) -> Response {
    let mut reply = StatusCode::FOUND.into_response();
    let headers = reply.headers_mut();
    for cookie in cookies {
        headers.append(header::SET_COOKIE, cookie.clone());
    }
    private(headers);
    if let Ok(location) = HeaderValue::from_str(&format!("{}/reader/?signin={result}", api.base)) {
        headers.insert(header::LOCATION, location);
    }
    reply
}

/// A failure answered after the callback cleared the binding cookie: Kotlin's appended cookie stays on it.
fn failure_with(e: &Error, cookies: &[HeaderValue]) -> Response {
    let mut reply = failure(e);
    for cookie in cookies {
        reply.headers_mut().append(header::SET_COOKIE, cookie.clone());
    }
    reply
}

/// The reader the cookie signs in, who is linking an account; their refusal as Kotlin answers it; or `None` to give
/// the request to Kotlin, which couldn't be asked whether it serves a library.
async fn linking_reader(api: &Arc<Api>, headers: &HeaderMap) -> Option<Result<String, Response>> {
    if !api.library_served().await? {
        return Some(Err(finish(api, "sign_in_required", &[])));
    }
    Some(
        match api
            .principal_of(cookie(headers, READER_COOKIE).map(str::to_owned))
            .await
        {
            Ok(Some(principal)) => Ok(principal),
            Ok(None) => Err(finish(api, "sign_in_required", &[])),
            Err(e) => Err(failure(&e)),
        },
    )
}

/// `GET /api/v2/auth/oidc/start`: sends the browser to the provider, bound to this browser by a cookie.
pub(super) async fn start(api: &Arc<Api>, request: Request) -> Result<Response, Request> {
    let Ok(key) = api.installation_key().await else {
        return Err(request);
    };
    let client = match api.provider(key).await {
        Ok(Some(client)) => client,
        Ok(None) => return Ok(error(StatusCode::NOT_FOUND, "oidc_not_configured")),
        Err(e) => return Ok(failure(&e)),
    };
    let intent = query(request.uri(), "intent").map_or_else(|| "sign-in".to_owned(), std::borrow::Cow::into_owned);
    let link = match intent.as_str() {
        "sign-in" => false,
        "link" => true,
        _ => return Ok(error(StatusCode::BAD_REQUEST, "invalid_oidc_intent")),
    };
    let claimed = api
        .db(|store| store.read(owner::name))
        .await
        .map(|owner| owner.is_some());
    match claimed {
        Ok(true) => {}
        Ok(false) => return Ok(finish(api, "reader_unavailable", &[])),
        Err(e) => return Ok(failure(&e)),
    }
    // Linking needs a reader signed in here; the reader cookie is SameSite=Strict, so another site can't start it.
    let principal = if link {
        if api_key_cookie(&request) {
            return Err(request);
        }
        let reader = linking_reader(api, request.headers()).await;
        match reader {
            None => return Err(request),
            Some(Ok(principal)) => Some(principal),
            Some(Err(reply)) => return Ok(reply),
        }
    } else {
        None
    };
    let authorization = match client.authorization().await {
        Ok(authorization) => authorization,
        Err(refused) => return Ok(finish(api, refused.0, &[])),
    };
    let binding = match wordperch_crypto::tokens::secret_token() {
        Ok(binding) => binding,
        Err(e) => return Ok(super::support::internal(&e.to_string())),
    };
    let kept = {
        let (state, binding, verifier, nonce) = (
            authorization.state.clone(),
            binding.clone(),
            authorization.code_verifier.clone(),
            authorization.nonce.clone(),
        );
        api.db(move |store| {
            store.write(|tx| {
                oidc_sign_in::start(
                    tx,
                    &state,
                    &binding,
                    &verifier,
                    &nonce,
                    principal.as_deref(),
                    wordperch_accounts::now(),
                )
            })
        })
        .await
    };
    if let Err(e) = kept {
        return Ok(failure(&e));
    }
    // Lax, because the provider sends the browser back with a cross-site navigation.
    let path = binding_path(api);
    let cookie = Cookie {
        name: BINDING,
        value: &binding,
        max_age: oidc_sign_in::PENDING_SECONDS,
        expires_epoch: false,
        path: &path,
        secure: client.settings.redirect_uri.starts_with("https:"),
        same_site: "Lax",
    };
    let mut reply = StatusCode::FOUND.into_response();
    let headers = reply.headers_mut();
    headers.append(header::SET_COOKIE, cookie.header());
    private(headers);
    match HeaderValue::from_str(&authorization.url) {
        Ok(location) => {
            headers.insert(header::LOCATION, location);
            Ok(reply)
        }
        Err(_) => Ok(super::support::internal("the provider's address can't be sent")),
    }
}

/// `GET /api/v2/auth/oidc/callback`: where the provider returns the browser.
#[expect(clippy::too_many_lines, reason = "Kotlin's callback, step for step")]
pub(super) async fn callback(api: &Arc<Api>, request: Request) -> Result<Response, Request> {
    let Ok(key) = api.installation_key().await else {
        return Err(request);
    };
    let client = match api.provider(key.clone()).await {
        Ok(Some(client)) => client,
        Ok(None) => return Ok(error(StatusCode::NOT_FOUND, "oidc_not_configured")),
        Err(e) => return Ok(failure(&e)),
    };
    let secure = client.settings.redirect_uri.starts_with("https:");
    let binding = cookie(request.headers(), BINDING).map(str::to_owned);
    let path = binding_path(api);
    let clear = Cookie {
        name: BINDING,
        value: "",
        max_age: 0,
        expires_epoch: true,
        path: &path,
        secure,
        same_site: "Lax",
    }
    .header();
    let mut cookies = vec![clear];
    let uri = request.uri();
    let Some(state) = query(uri, "state")
        .filter(|s| token_shaped(s))
        .map(std::borrow::Cow::into_owned)
    else {
        return Ok(finish(api, "oidc_state_invalid", &cookies));
    };
    let pending = api
        .db(move |store| {
            store.write(|tx| oidc_sign_in::take(tx, &state, binding.as_deref(), wordperch_accounts::now()))
        })
        .await;
    let pending = match pending {
        Ok(Some(pending)) => pending,
        Ok(None) => return Ok(finish(api, "oidc_state_invalid", &cookies)),
        Err(e) => return Ok(failure_with(&e, &cookies)),
    };
    if let Some(refusal) = query(uri, "error") {
        let result = if refusal == "access_denied" {
            "oidc_cancelled"
        } else {
            "oidc_failed"
        };
        return Ok(finish(api, result, &cookies));
    }
    let Some(code) = query(uri, "code").filter(|c| !c.is_empty() && kotlin::utf16_len(c) <= 2048) else {
        return Ok(finish(api, "oidc_failed", &cookies));
    };
    let identity = match client
        .complete(&code, &pending.code_verifier, &pending.nonce, wordperch_accounts::now)
        .await
    {
        Ok(identity) => identity,
        Err(refused) => return Ok(finish(api, refused.0, &cookies)),
    };
    let Some(role) = identity.role else {
        return Ok(finish(api, "oidc_role_denied", &cookies));
    };
    let now = wordperch_accounts::now();

    if let Some(principal) = pending.principal {
        let who = identity.clone();
        let linked = api
            .db(move |store| store.write(|tx| oidc_sign_in::link(tx, &principal, &who, role, now)))
            .await;
        return Ok(match linked {
            Ok(true) => finish(api, "oidc_linked", &cookies),
            Ok(false) => finish(api, "oidc_identity_in_use", &cookies),
            Err(e) => failure_with(&e, &cookies),
        });
    }

    let who = identity.clone();
    let principal = api
        .db(move |store| store.write(|tx| oidc_sign_in::reader_for(tx, &who, role, now)))
        .await;
    let principal = match principal {
        Ok(principal) => principal,
        Err(e) => return Ok(failure_with(&e, &cookies)),
    };
    let reader_token = match principal.clone() {
        Some(reader) => {
            if api.library_served().await != Some(true) {
                return Ok(finish(api, "reader_unavailable", &cookies));
            }
            let session = api
                .db(move |store| store.write(|tx| oidc_sign_in::reader_session(tx, &reader, wordperch_accounts::now())))
                .await;
            match session {
                Ok(token) => Some(token),
                Err(Error::Failure(reason)) => return Ok(finish(api, reason, &cookies)),
                Err(e) => return Ok(failure_with(&e, &cookies)),
            }
        }
        None => None,
    };
    let owner_token = if role == "administrator" {
        match api
            .db(|store| store.write(|tx| oidc_sign_in::owner_session(tx, wordperch_accounts::now())))
            .await
        {
            Ok(token) => token,
            Err(e) => return Ok(failure_with(&e, &cookies)),
        }
    } else {
        None
    };
    if reader_token.is_none() && owner_token.is_none() {
        return Ok(finish(api, "oidc_not_linked", &cookies));
    }
    // Recorded before the browser gets anything, so every session from this sign-in ends when the provider ends it.
    let id = match wordperch_accounts::uuid() {
        Ok(id) => id,
        Err(e) => return Ok(failure_with(&e, &cookies)),
    };
    let sealed = match (&identity.refresh_token, &key) {
        (Some(token), Some(key)) => match key.encrypt(token.as_bytes(), &aad::oidc_refresh_token(&id)) {
            Ok(sealed) => Some(sealed),
            Err(e) => return Ok(super::support::internal(&e.to_string())),
        },
        _ => None,
    };
    let confirmed = client.settings.confirmed_seconds;
    let recorded = {
        let (reader, owner) = (reader_token.clone(), owner_token.clone());
        let principal = principal.filter(|_| reader.is_some());
        api.db(move |store| {
            store.write(|tx| {
                provider_sessions::record(
                    tx,
                    &id,
                    &identity,
                    role,
                    principal.as_deref(),
                    reader.as_deref(),
                    owner.as_deref(),
                    sealed.as_deref(),
                    wordperch_accounts::now(),
                    confirmed,
                )
            })
        })
        .await
    };
    if let Err(e) = recorded {
        return Ok(failure_with(&e, &cookies));
    }
    let path = api.cookie_path();
    if let Some(token) = &reader_token {
        cookies.push(
            Cookie {
                name: READER_COOKIE,
                value: token,
                max_age: reader::COOKIE_SECONDS,
                expires_epoch: false,
                path,
                secure,
                same_site: "Strict",
            }
            .header(),
        );
    }
    if let Some(token) = &owner_token {
        cookies.push(
            Cookie {
                name: OWNER_COOKIE,
                value: token,
                max_age: owner::SESSION_SECONDS,
                expires_epoch: false,
                path,
                secure,
                same_site: "Strict",
            }
            .header(),
        );
    }
    let result = if reader_token.is_some() {
        "signed_in"
    } else {
        "owner_signed_in"
    };
    Ok(finish(api, result, &cookies))
}

/// Ktor's `contentType().match(FormUrlEncoded)`: the type and subtype, parameters ignored.
fn is_form(request: &Request) -> bool {
    request
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|t| t.trim().eq_ignore_ascii_case("application/x-www-form-urlencoded"))
}

/// Ktor's `decodeURLQueryComponent`: `+` is a space, and a `%` must start two hex digits.
fn decode_component(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' => {
                let hex = text.get(i + 1..i + 3)?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                i += 2;
            }
            b => out.push(b),
        }
        i += 1;
    }
    Some(String::from_utf8_lossy(&out).into_owned())
}

/// The one `logout_token` in a form body (Ktor's `parseQueryString(...).getAll(...)?.singleOrNull()`).
fn logout_token(body: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(body).ok()?;
    let mut found = Vec::new();
    for pair in text.split('&').filter(|p| !p.is_empty()) {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        if decode_component(name)? == "logout_token" {
            found.push(decode_component(value)?);
        }
    }
    (found.len() == 1).then(|| found.remove(0))
}

/// Kotlin set `Cache-Control: no-store` before anything else, so its error replies carry it twice.
fn logout_error(status: StatusCode, code: &str) -> Response {
    let mut reply = error(status, code);
    reply
        .headers_mut()
        .append(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    reply
}

/// `POST /api/v2/auth/oidc/backchannel-logout`: the provider ends sign-ins from its own server.
pub(super) async fn back_channel(api: &Arc<Api>, request: Request) -> Result<Response, Request> {
    let Ok(key) = api.installation_key().await else {
        return Err(request);
    };
    let client = match api.provider(key).await {
        Ok(Some(client)) => client,
        Ok(None) => return Ok(logout_error(StatusCode::NOT_FOUND, "oidc_not_configured")),
        Err(e) => return Ok(with_no_store(failure(&e))),
    };
    if !is_form(&request) {
        return Ok(logout_error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "expected_form"));
    }
    let body = match to_bytes(request.into_body(), LOGOUT_BODY_BYTES + 1).await {
        Ok(bytes) if bytes.len() <= LOGOUT_BODY_BYTES => bytes,
        _ => return Ok(logout_error(StatusCode::PAYLOAD_TOO_LARGE, "request_too_large")),
    };
    let Some(token) = logout_token(&body) else {
        return Ok(logout_error(StatusCode::BAD_REQUEST, "invalid_request"));
    };
    let logout = match client.verify_logout(&token, wordperch_accounts::now).await {
        Ok(logout) => logout,
        // The provider can retry an unreachable key set; anything else about the token is final.
        Err(refused) if refused.0 == "oidc_unavailable" => {
            return Ok(logout_error(StatusCode::SERVICE_UNAVAILABLE, "oidc_unavailable"));
        }
        Err(_) => return Ok(logout_error(StatusCode::BAD_REQUEST, "invalid_request")),
    };
    let ended = api
        .db(move |store| store.write(|tx| provider_sessions::logout(tx, &logout, wordperch_accounts::now())))
        .await;
    if let Err(e) = ended {
        return Ok(with_no_store(failure(&e)));
    }
    let mut reply = (StatusCode::OK, Body::empty()).into_response();
    let headers = reply.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=UTF-8"),
    );
    Ok(reply)
}

fn with_no_store(mut reply: Response) -> Response {
    reply
        .headers_mut()
        .append(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    reply
}

/// Starts the one-minute round of provider checks, for as long as `api` lives.
pub(crate) fn spawn_rounds(api: &Arc<Api>) {
    let api = Arc::downgrade(api);
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            let Some(api) = Weak::upgrade(&api) else { return };
            if let Err(e) = round(&api).await {
                tracing::warn!(error = %e, "the identity-provider session check failed");
            }
        }
    });
}

/// One round (Kotlin's `ProviderSessions.round`): ends sign-ins the provider hasn't confirmed in time, then asks the
/// provider about up to 50 that are due a check.
async fn round(api: &Arc<Api>) -> wordperch_accounts::Result<()> {
    if !*api.upstream.ready_signal().borrow() {
        return Ok(());
    }
    let Ok(key) = api.installation_key().await else {
        return Ok(());
    };
    let Some(client) = api.provider(key).await? else {
        return Ok(());
    };
    let (check, confirmed) = (client.settings.check_seconds, client.settings.confirmed_seconds);
    let due = api
        .db(move |store| store.write(|tx| provider_sessions::due(tx, wordperch_accounts::now(), check, confirmed, 50)))
        .await?;
    for sign in due {
        check_one(api, &client, sign).await?;
    }
    Ok(())
}

async fn check_one(api: &Arc<Api>, client: &Client, sign: provider_sessions::Due) -> wordperch_accounts::Result<()> {
    let Ok(key) = api.installation_key().await else {
        // Kotlin couldn't be asked whether its key is loaded: leave this sign-in for the next round.
        return Ok(());
    };
    let context = aad::oidc_refresh_token(&sign.id);
    let token = key
        .as_ref()
        .and_then(|k| k.decrypt(&sign.sealed, &context).ok())
        .map(|plain| String::from_utf8_lossy(&plain).into_owned());
    let Some(token) = token else {
        // Can't be checked any more: it ends when the confirmed window runs out.
        let id = sign.id;
        return api
            .db(move |store| store.write(|tx| provider_sessions::unrefreshable(tx, &id)))
            .await;
    };
    let outcome = client.refresh(&token, &sign.subject, wordperch_accounts::now).await;
    let confirmed = client.settings.confirmed_seconds;
    let (id, kept_role) = (sign.id, sign.role);
    match outcome {
        Refresh::Unavailable => Ok(()),
        Refresh::Rejected => {
            api.db(move |store| store.write(|tx| provider_sessions::rejected(tx, &id)))
                .await
        }
        Refresh::Renewed { refresh_token, claims } => {
            let renewed = match (refresh_token, &key) {
                (Some(token), Some(key)) => key.encrypt(token.as_bytes(), &context).ok(),
                _ => None,
            };
            let role = match &claims {
                Some(claims) => client.role(claims).map(str::to_owned),
                None => Some(kept_role),
            };
            api.db(move |store| {
                store.write(|tx| match &role {
                    None => provider_sessions::rejected(tx, &id),
                    Some(role) => provider_sessions::confirmed(
                        tx,
                        &id,
                        role,
                        renewed.as_deref(),
                        wordperch_accounts::now(),
                        confirmed,
                    ),
                })
            })
            .await
        }
    }
}
