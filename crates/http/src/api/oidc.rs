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
use wordperch_accounts_api::outside::{Linking, Opening, OutsideIdentity as _};
use wordperch_accounts_api::{oidc_sign_in, provider_sessions, reader};
use wordperch_core::utf16;
use wordperch_crypto::aad;
use wordperch_store::Error;

use super::sign_in::READER_COOKIE;
use super::support::{Cookie, cookie, error, failure, private, query};
use super::{Api, diagnostics};
use crate::Services;

const BINDING: &str = "wordperch-oidc";
const ACCOUNT_NEEDED: &str = "oidc_account_needed";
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
    let key = api.installation_key();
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
                let started = oidc_sign_in::Started {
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
    let key = api.installation_key();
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
    let (principal, token) = match opened(api, &identity, role, now, &cookies).await {
        Ok(found) => found,
        Err(reply) => return reply,
    };
    let sealing = Sealing {
        key: key.as_deref(),
        role,
        confirmed: client.settings().confirmed_seconds,
    };
    if let Err(reply) = record(api, identity, sealing, principal, &token, &cookies).await {
        return reply;
    }
    cookies.push(
        Cookie {
            name: READER_COOKIE,
            value: &token,
            max_age: reader::COOKIE_SECONDS,
            expires_epoch: false,
            path: api.cookie_path(),
            secure,
            same_site: "Strict",
        }
        .header(),
    );
    finish(api, "signed_in", &cookies)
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
        .db(move |store| store.write(|tx| S::AccountsOutside::link(tx, &principal, &who, role, now)))
        .await;
    match linked {
        Ok(Linking::Linked) => finish(api, "oidc_linked", cookies),
        Ok(Linking::InUse) => finish(api, "oidc_identity_in_use", cookies),
        Ok(Linking::AccountNeeded) => finish(api, ACCOUNT_NEEDED, cookies),
        Err(e) => failure_with(&e, cookies),
    }
}

async fn opened<S: Services>(
    api: &Arc<Api<S>>,
    identity: &Identity,
    role: &'static str,
    now: i64,
    cookies: &[HeaderValue],
) -> Result<(String, String), Response> {
    let who = identity.clone();
    let opening = api
        .db(move |store| store.write(|tx| S::AccountsOutside::open(tx, &who, role, now)))
        .await
        .map_err(|e| failure_with(&e, cookies))?;
    match opening {
        Opening::Opened { principal, token } => Ok((principal, token)),
        Opening::NotLinked => Err(finish(api, "oidc_not_linked", cookies)),
        Opening::AccountNeeded => Err(finish(api, ACCOUNT_NEEDED, cookies)),
    }
}

async fn record<S: Services>(
    api: &Arc<Api<S>>,
    identity: Identity,
    sealing: Sealing<'_>,
    principal: String,
    token: &str,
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
    let token = token.to_owned();
    api.db(move |store| {
        store.write(|tx| {
            let sign_in = provider_sessions::SignIn {
                id: &id,
                identity: &identity,
                role,
                principal: &principal,
                token: &token,
                sealed: sealed.as_deref(),
            };
            S::AccountsProviderSessions::record(tx, sign_in, wordperch_store::now(), confirmed)
        })
    })
    .await
    .map_err(|e| failure_with(&e, cookies))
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
    let key = api.installation_key();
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
            if let Err(e) = diagnostics::round("sign_in_provider", round(&api)).await {
                tracing::warn!(error = %e, "the identity-provider session check failed");
            }
        }
    });
}

async fn round<S: Services>(api: &Arc<Api<S>>) -> wordperch_store::Result<()> {
    let key = api.installation_key();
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
    let key = api.installation_key();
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
