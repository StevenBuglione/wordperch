use std::sync::{Arc, Weak};
use std::time::Duration;
use wordperch_accounts_api::Common as _;
use wordperch_accounts_api::oidc_sign_in::OidcSignIn as _;
use wordperch_accounts_api::owner::Owner as _;
use wordperch_accounts_api::provider_sessions::ProviderSessions as _;

use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use wordperch_accounts_api::oidc::OidcClient as _;
use wordperch_accounts_api::oidc::{Identity, Refresh};
use wordperch_accounts_api::{oidc_sign_in, owner, provider_sessions, reader};
use wordperch_core::utf16;
use wordperch_crypto::aad;
use wordperch_store::Error;

use super::Api;
use super::sign_in::{OWNER_COOKIE, READER_COOKIE};
use super::support::{Cookie, cookie, error, failure, private, query};
use crate::Services;

const BINDING: &str = "wordperch-oidc";
const LOGOUT_BODY_BYTES: usize = 32_768;

fn binding_path<S: Services>(api: &Api<S>) -> String {
    format!("{}/api/v2/auth/oidc", api.base)
}

fn finish<S: Services>(api: &Api<S>, result: &str, cookies: &[HeaderValue]) -> Response {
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

fn failure_with(e: &Error, cookies: &[HeaderValue]) -> Response {
    let mut reply = failure(e);
    for cookie in cookies {
        reply.headers_mut().append(header::SET_COOKIE, cookie.clone());
    }
    reply
}

async fn linking_reader<S: Services>(api: &Arc<Api<S>>, headers: &HeaderMap) -> Result<String, Response> {
    if !api.serves_library().await {
        return Err(finish(api, "sign_in_required", &[]));
    }
    match api
        .principal_of(cookie(headers, READER_COOKIE).map(str::to_owned))
        .await
    {
        Ok(Some(principal)) => Ok(principal),
        Ok(None) => Err(finish(api, "sign_in_required", &[])),
        Err(e) => Err(failure(&e)),
    }
}

pub(super) async fn start<S: Services>(api: &Arc<Api<S>>, request: Request) -> Response {
    let key = api.installation_key().await;
    let client = match api.provider(key).await {
        Ok(Some(client)) => client,
        Ok(None) => return error(StatusCode::NOT_FOUND, "oidc_not_configured"),
        Err(e) => return failure(&e),
    };
    let intent = query(request.uri(), "intent").unwrap_or_else(|| "sign-in".to_owned());
    let link = match intent.as_str() {
        "sign-in" => false,
        "link" => true,
        _ => return error(StatusCode::BAD_REQUEST, "invalid_oidc_intent"),
    };
    let claimed = api
        .db(|store| store.read(S::AccountsOwner::name))
        .await
        .map(|owner| owner.is_some());
    match claimed {
        Ok(true) => {}
        Ok(false) => return finish(api, "reader_unavailable", &[]),
        Err(e) => return failure(&e),
    }
    let principal = if link {
        match linking_reader(api, request.headers()).await {
            Ok(principal) => Some(principal),
            Err(reply) => return reply,
        }
    } else {
        None
    };
    let authorization = match client.authorization().await {
        Ok(authorization) => authorization,
        Err(refused) => return finish(api, refused.0, &[]),
    };
    let binding = match wordperch_crypto::tokens::secret_token() {
        Ok(binding) => binding,
        Err(e) => return super::support::internal(&e.to_string()),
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
                let started = wordperch_accounts_api::oidc_sign_in::Started {
                    state: &state,
                    binding: &binding,
                    code_verifier: &verifier,
                    nonce: &nonce,
                    principal: principal.as_deref(),
                };
                S::AccountsOidcSignIn::start(tx, started, wordperch_store::now())
            })
        })
        .await
    };
    if let Err(e) = kept {
        return failure(&e);
    }
    let path = binding_path(api);
    let cookie = Cookie {
        name: BINDING,
        value: &binding,
        max_age: oidc_sign_in::PENDING_SECONDS,
        expires_epoch: false,
        path: &path,
        secure: client.settings().redirect_uri.starts_with("https:"),
        same_site: "Lax",
    };
    to_provider(&cookie, &authorization.url)
}

fn to_provider(cookie: &Cookie<'_>, url: &str) -> Response {
    let mut reply = StatusCode::FOUND.into_response();
    let headers = reply.headers_mut();
    headers.append(header::SET_COOKIE, cookie.header());
    private(headers);
    match HeaderValue::from_str(url) {
        Ok(location) => {
            headers.insert(header::LOCATION, location);
            reply
        }
        Err(_) => super::support::internal("the provider's address can't be sent"),
    }
}

pub(super) async fn callback<S: Services>(api: &Arc<Api<S>>, request: Request) -> Response {
    let key = api.installation_key().await;
    let client = match api.provider(key.clone()).await {
        Ok(Some(client)) => client,
        Ok(None) => return error(StatusCode::NOT_FOUND, "oidc_not_configured"),
        Err(e) => return failure(&e),
    };
    let secure = client.settings().redirect_uri.starts_with("https:");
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
    let (pending, code) = match pending_sign_in(api, request.uri(), binding, &cookies).await {
        Ok(found) => found,
        Err(reply) => return reply,
    };
    let identity = match client
        .complete(&code, &pending.code_verifier, &pending.nonce, wordperch_store::now)
        .await
    {
        Ok(identity) => identity,
        Err(refused) => return finish(api, refused.0, &cookies),
    };
    let Some(role) = identity.role else {
        return finish(api, "oidc_role_denied", &cookies);
    };
    let now = wordperch_store::now();
    if let Some(principal) = pending.principal {
        return link(api, principal, &identity, role, now, &cookies).await;
    }
    let (principal, tokens) = match sessions(api, &identity, role, now, &cookies).await {
        Ok(found) => found,
        Err(reply) => return reply,
    };
    let sealing = Sealing {
        key: key.as_deref(),
        role,
        confirmed: client.settings().confirmed_seconds,
    };
    if let Err(reply) = record(api, identity, sealing, principal, &tokens, &cookies).await {
        return reply;
    }
    let path = api.cookie_path();
    if let Some(token) = &tokens.reader {
        cookies.push(session_cookie(
            READER_COOKIE,
            token,
            reader::COOKIE_SECONDS,
            path,
            secure,
        ));
    }
    if let Some(token) = &tokens.owner {
        cookies.push(session_cookie(
            OWNER_COOKIE,
            token,
            owner::SESSION_SECONDS,
            path,
            secure,
        ));
    }
    let result = if tokens.reader.is_some() {
        "signed_in"
    } else {
        "owner_signed_in"
    };
    finish(api, result, &cookies)
}

struct Tokens {
    reader: Option<String>,
    owner: Option<String>,
}

#[derive(Clone, Copy)]
struct Sealing<'a> {
    key: Option<&'a wordperch_crypto::tink::Aead>,
    role: &'static str,
    confirmed: i64,
}

async fn pending_sign_in<S: Services>(
    api: &Arc<Api<S>>,
    uri: &axum::http::Uri,
    binding: Option<String>,
    cookies: &[HeaderValue],
) -> Result<(oidc_sign_in::Pending, String), Response> {
    let Some(state) = query(uri, "state").filter(|s| S::Accounts::token_shaped(s)) else {
        return Err(finish(api, "oidc_state_invalid", cookies));
    };
    let pending = api
        .db(move |store| {
            store.write(|tx| S::AccountsOidcSignIn::take(tx, &state, binding.as_deref(), wordperch_store::now()))
        })
        .await;
    let pending = match pending {
        Ok(Some(pending)) => pending,
        Ok(None) => return Err(finish(api, "oidc_state_invalid", cookies)),
        Err(e) => return Err(failure_with(&e, cookies)),
    };
    if let Some(refusal) = query(uri, "error") {
        let result = if refusal == "access_denied" {
            "oidc_cancelled"
        } else {
            "oidc_failed"
        };
        return Err(finish(api, result, cookies));
    }
    let Some(code) = query(uri, "code").filter(|c| !c.is_empty() && utf16::utf16_len(c) <= 2048) else {
        return Err(finish(api, "oidc_failed", cookies));
    };
    Ok((pending, code))
}

async fn link<S: Services>(
    api: &Arc<Api<S>>,
    principal: String,
    identity: &Identity,
    role: &'static str,
    now: i64,
    cookies: &[HeaderValue],
) -> Response {
    let who = identity.clone();
    let linked = api
        .db(move |store| store.write(|tx| S::AccountsOidcSignIn::link(tx, &principal, &who, role, now)))
        .await;
    match linked {
        Ok(true) => finish(api, "oidc_linked", cookies),
        Ok(false) => finish(api, "oidc_identity_in_use", cookies),
        Err(e) => failure_with(&e, cookies),
    }
}

async fn sessions<S: Services>(
    api: &Arc<Api<S>>,
    identity: &Identity,
    role: &'static str,
    now: i64,
    cookies: &[HeaderValue],
) -> Result<(Option<String>, Tokens), Response> {
    let who = identity.clone();
    let principal = api
        .db(move |store| store.write(|tx| S::AccountsOidcSignIn::reader_for(tx, &who, role, now)))
        .await
        .map_err(|e| failure_with(&e, cookies))?;
    let reader = reader_session(api, principal.clone(), cookies).await?;
    let owner = owner_session(api, role, cookies).await?;
    if reader.is_none() && owner.is_none() {
        return Err(finish(api, "oidc_not_linked", cookies));
    }
    Ok((principal, Tokens { reader, owner }))
}

async fn record<S: Services>(
    api: &Arc<Api<S>>,
    identity: Identity,
    sealing: Sealing<'_>,
    principal: Option<String>,
    tokens: &Tokens,
    cookies: &[HeaderValue],
) -> Result<(), Response> {
    let id = wordperch_store::uuid().map_err(|e| failure_with(&e, cookies))?;
    let sealed = match (&identity.refresh_token, sealing.key) {
        (Some(token), Some(key)) => match key.encrypt(token.as_bytes(), &aad::oidc_refresh_token(&id)) {
            Ok(sealed) => Some(sealed),
            Err(e) => return Err(super::support::internal(&e.to_string())),
        },
        _ => None,
    };
    let (role, confirmed) = (sealing.role, sealing.confirmed);
    let (reader, owner) = (tokens.reader.clone(), tokens.owner.clone());
    let principal = principal.filter(|_| reader.is_some());
    api.db(move |store| {
        store.write(|tx| {
            let sign_in = wordperch_accounts_api::provider_sessions::SignIn {
                id: &id,
                identity: &identity,
                role,
                principal: principal.as_deref(),
                reader_token: reader.as_deref(),
                owner_token: owner.as_deref(),
                sealed: sealed.as_deref(),
            };
            S::AccountsProviderSessions::record(tx, sign_in, wordperch_store::now(), confirmed)
        })
    })
    .await
    .map_err(|e| failure_with(&e, cookies))
}

async fn reader_session<S: Services>(
    api: &Arc<Api<S>>,
    principal: Option<String>,
    cookies: &[HeaderValue],
) -> Result<Option<String>, Response> {
    let Some(reader) = principal else {
        return Ok(None);
    };
    if !api.serves_library().await {
        return Err(finish(api, "reader_unavailable", cookies));
    }
    let session = api
        .db(move |store| store.write(|tx| S::AccountsOidcSignIn::reader_session(tx, &reader, wordperch_store::now())))
        .await;
    match session {
        Ok(token) => Ok(Some(token)),
        Err(Error::Failure(reason)) => Err(finish(api, reason, cookies)),
        Err(e) => Err(failure_with(&e, cookies)),
    }
}

async fn owner_session<S: Services>(
    api: &Arc<Api<S>>,
    role: &str,
    cookies: &[HeaderValue],
) -> Result<Option<String>, Response> {
    if role != "administrator" {
        return Ok(None);
    }
    api.db(|store| store.write(|tx| S::AccountsOidcSignIn::owner_session(tx, wordperch_store::now())))
        .await
        .map_err(|e| failure_with(&e, cookies))
}

fn session_cookie(name: &str, token: &str, max_age: i64, path: &str, secure: bool) -> HeaderValue {
    Cookie {
        name,
        value: token,
        max_age,
        expires_epoch: false,
        path,
        secure,
        same_site: "Strict",
    }
    .header()
}

fn is_form(request: &Request) -> bool {
    request
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|t| t.trim().eq_ignore_ascii_case("application/x-www-form-urlencoded"))
}

fn decode_component(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while let Some(&byte) = bytes.get(i) {
        match byte {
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

fn logout_error(status: StatusCode, code: &str) -> Response {
    let mut reply = error(status, code);
    reply
        .headers_mut()
        .append(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    reply
}

pub(super) async fn back_channel<S: Services>(api: &Arc<Api<S>>, request: Request) -> Response {
    let key = api.installation_key().await;
    let client = match api.provider(key).await {
        Ok(Some(client)) => client,
        Ok(None) => return logout_error(StatusCode::NOT_FOUND, "oidc_not_configured"),
        Err(e) => return with_no_store(failure(&e)),
    };
    if !is_form(&request) {
        return logout_error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "expected_form");
    }
    let body = match to_bytes(request.into_body(), LOGOUT_BODY_BYTES + 1).await {
        Ok(bytes) if bytes.len() <= LOGOUT_BODY_BYTES => bytes,
        _ => return logout_error(StatusCode::PAYLOAD_TOO_LARGE, "request_too_large"),
    };
    let Some(token) = logout_token(&body) else {
        return logout_error(StatusCode::BAD_REQUEST, "invalid_request");
    };
    let logout = match client.verify_logout(&token, wordperch_store::now).await {
        Ok(logout) => logout,
        Err(refused) if refused.0 == "oidc_unavailable" => {
            return logout_error(StatusCode::SERVICE_UNAVAILABLE, "oidc_unavailable");
        }
        Err(_) => return logout_error(StatusCode::BAD_REQUEST, "invalid_request"),
    };
    let ended = api
        .db(move |store| store.write(|tx| S::AccountsProviderSessions::logout(tx, &logout, wordperch_store::now())))
        .await;
    if let Err(e) = ended {
        return with_no_store(failure(&e));
    }
    let mut reply = (StatusCode::OK, Body::empty()).into_response();
    let headers = reply.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=UTF-8"),
    );
    reply
}

fn with_no_store(mut reply: Response) -> Response {
    reply
        .headers_mut()
        .append(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    reply
}

pub(crate) fn spawn_rounds<S: Services>(api: &Arc<Api<S>>) {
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

async fn round<S: Services>(api: &Arc<Api<S>>) -> wordperch_store::Result<()> {
    let key = api.installation_key().await;
    let Some(client) = api.provider(key).await? else {
        return Ok(());
    };
    let (check, confirmed) = (client.settings().check_seconds, client.settings().confirmed_seconds);
    let due = api
        .db(move |store| {
            store.write(|tx| S::AccountsProviderSessions::due(tx, wordperch_store::now(), check, confirmed, 50))
        })
        .await?;
    for sign in due {
        check_one(api, &client, sign).await?;
    }
    Ok(())
}

async fn check_one<S: Services>(
    api: &Arc<Api<S>>,
    client: &S::AccountsOidc,
    sign: provider_sessions::Due,
) -> wordperch_store::Result<()> {
    let key = api.installation_key().await;
    let context = aad::oidc_refresh_token(&sign.id);
    let token = key
        .as_ref()
        .and_then(|k| k.decrypt(&sign.sealed, &context).ok())
        .map(|plain| String::from_utf8_lossy(&plain).into_owned());
    let Some(token) = token else {
        let id = sign.id;
        return api
            .db(move |store| store.write(|tx| S::AccountsProviderSessions::unrefreshable(tx, &id)))
            .await;
    };
    let outcome = client.refresh(&token, &sign.subject, wordperch_store::now).await;
    let confirmed = client.settings().confirmed_seconds;
    let (id, kept_role) = (sign.id, sign.role);
    match outcome {
        Refresh::Unavailable => Ok(()),
        Refresh::Rejected => {
            api.db(move |store| store.write(|tx| S::AccountsProviderSessions::rejected(tx, &id)))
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
                    None => S::AccountsProviderSessions::rejected(tx, &id),
                    Some(role) => S::AccountsProviderSessions::confirmed(
                        tx,
                        &id,
                        role,
                        renewed.as_deref(),
                        wordperch_store::now(),
                        confirmed,
                    ),
                })
            })
            .await
        }
    }
}
