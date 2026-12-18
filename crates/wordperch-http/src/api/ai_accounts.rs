//! A reader's own AI accounts (M8 slice 6, Kotlin `providers/AiSignInRoutes.kt`): which providers they may connect
//! and how each stands, the provider's own sign-in (a pasted code, a device code or an API key checked by the
//! provider), the QR handoff a TV shows and the same reader's phone redeems, and sign-out. A paired TV only sees
//! whether each is connected and makes the QR code; it never starts a sign-in.
//!
//! Rust takes these while it runs Intelligence (`WORDPERCH_RUST_INTELLIGENCE`, on by default since S9, and no local
//! model). Sign-ins and
//! handoffs live in this process's memory (S24), as in Kotlin's: a restart ends them. No answer carries a token, a
//! code or a key.

use std::sync::{Arc, Weak};

use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use serde::{Deserialize, Serialize};
use wordperch_accounts::{Error, now, reader as accounts, vault};
use wordperch_intelligence::providers::accounts::{Accounts, Entry, Wiring};
use wordperch_intelligence::providers::hosting::Hosting;
use wordperch_intelligence::providers::{AccountStatus, Surface, code, opencode};

use super::Api;
use super::account::{Call, Private, Stop, finish, id_in, no_content, ok, token, trusted, untrusted};
use super::support::{cookie, error};

const READER_COOKIE: &str = "wordperch-reader";
const DISPLAY_COOKIE: &str = "wordperch-display";

/// OpenRouter's API when the environment names no other.
const OPENROUTER_API: &str = "https://openrouter.ai/api/v1";
/// The trust store the key relay's image is built with.
const TRUST_STORE: &str = "/etc/ssl/certs/ca-certificates.crt";

#[derive(Debug, Clone)]
pub(super) enum Route {
    List,
    Begin(String),
    Complete(String, String),
    Progress(String, String),
    Cancel(String, String),
    Handoff(String),
    Redeem(String),
    Disconnect(String),
}

/// `local` is the path after `/api/v2/`.
pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    if local == "me/ai" {
        return (*method == Method::GET).then_some(Route::List);
    }
    let rest = local.strip_prefix("me/ai/")?;
    let parts: Vec<&str> = rest.split('/').collect();
    let provider = super::segment(parts.first()?)?;
    Some(match (method, &parts[1..]) {
        (&Method::DELETE, []) => Route::Disconnect(provider),
        (&Method::POST, ["sign-in"]) => Route::Begin(provider),
        (&Method::POST, ["handoff"]) => Route::Handoff(provider),
        (&Method::POST, ["handoff", "redeem"]) => Route::Redeem(provider),
        (method, ["sign-in", flow]) => {
            let flow = super::segment(flow)?;
            match *method {
                Method::POST => Route::Complete(provider, flow),
                Method::GET => Route::Progress(provider, flow),
                Method::DELETE => Route::Cancel(provider, flow),
                _ => return None,
            }
        }
        _ => return None,
    })
}

/// The accounts this server offers, made once the agent host is known.
#[derive(Debug, Default)]
pub(super) struct Held(tokio::sync::OnceCell<Arc<Accounts>>);

pub(super) async fn accounts(api: &Arc<Api>) -> Result<Arc<Accounts>, Stop> {
    let held = api
        .ai_accounts
        .0
        .get_or_try_init(|| async {
            let store = api.store()?;
            let host = api.agent_host.host(api).await;
            let hosting = host.as_ref().map_or_else(Hosting::unavailable, Hosting::of);
            let weak: Weak<Api> = Arc::downgrade(api);
            let wiring = Wiring {
                store,
                aead: Arc::new(move || weak.upgrade().and_then(|api| api.aead())),
                relay: opencode::bundled_relay(hosting.runtime.clone(), TRUST_STORE.into()),
                hosting,
                openrouter_api: api
                    .config
                    .ai
                    .openrouter_api
                    .clone()
                    .unwrap_or_else(|| OPENROUTER_API.to_owned()),
            };
            let env = |name: &str| std::env::var(name).ok();
            Ok::<_, Error>(Arc::new(Accounts::new(&env, wiring)))
        })
        .await?;
    Ok(Arc::clone(held))
}

/// Answers an account route, or gives the request back for Kotlin.
pub(super) async fn serve(
    api: &Arc<Api>,
    request: axum::extract::Request,
    route: Route,
) -> Result<Response, axum::extract::Request> {
    if api.config.local_model {
        return Err(request);
    }
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let result = match route {
        Route::List => list(api, &call.parts).await,
        Route::Begin(provider) => begin(api, &call.parts, &provider).await,
        Route::Complete(provider, flow) => complete(api, &mut call, &provider, &flow).await,
        Route::Progress(provider, flow) => progress(api, &call.parts, &provider, &flow).await,
        Route::Cancel(provider, flow) => cancel(api, &call.parts, &provider, &flow).await,
        Route::Handoff(provider) => handoff(api, &call.parts, &provider).await,
        Route::Redeem(provider) => redeem(api, &mut call, &provider).await,
        Route::Disconnect(provider) => disconnect(api, &call.parts, &provider).await,
    };
    finish(call, Private::After, result)
}

fn surface(parts: &Parts) -> Surface {
    Surface::of(parts.headers.get("X-WordPerch-Surface").and_then(|v| v.to_str().ok()))
}

/// The reader behind `token` (a reader's session, or with `display` the TV's).
pub(super) async fn reader(api: &Arc<Api>, parts: &Parts, display: bool) -> Result<String, Stop> {
    let token = token(api, parts, display).await?;
    let grant = api
        .db(move |store| accounts::signed_in(store, token.as_deref(), display, now()))
        .await?;
    Ok(grant.id)
}

/// `signer()`: the signed-in reader on a device that may sign in. A TV is told to use another device.
async fn signer(api: &Arc<Api>, parts: &Parts) -> Result<(String, Surface), Stop> {
    if cookie(&parts.headers, READER_COOKIE).is_none() {
        let (status, code) = if cookie(&parts.headers, DISPLAY_COOKIE).is_some() {
            (StatusCode::FORBIDDEN, "ai_sign_in_on_tv")
        } else {
            (StatusCode::UNAUTHORIZED, "sign_in_required")
        };
        return Err(Stop::Reply(error(status, code)));
    }
    Ok((reader(api, parts, false).await?, surface(parts)))
}

async fn entry(api: &Arc<Api>, provider: &str) -> Result<Entry, Stop> {
    let accounts = accounts(api).await?;
    let provider = provider.to_owned();
    Ok(api.db(move |_| accounts.get(&provider)).await?)
}

fn guarded(trusted_origin: bool) -> Result<(), Stop> {
    if trusted_origin { Ok(()) } else { Err(untrusted()) }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Connection {
    provider: &'static str,
    label: &'static str,
    domain: &'static str,
    state: String,
    method: &'static str,
    last_used_at: Option<i64>,
    credential: Option<String>,
    tasks: Vec<String>,
    cost: Option<&'static str>,
    data_handling: Option<&'static str>,
    reason: Option<&'static str>,
    harness: Option<&'static str>,
    monogram: Option<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Connections {
    connections: Vec<Connection>,
    sign_in_here: bool,
}

/// `GET /me/ai`: each provider and how it stands for this reader. A paired TV reads it for the reader who approved it.
async fn list(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
    let mine = cookie(&parts.headers, READER_COOKIE).is_some();
    if !mine && cookie(&parts.headers, DISPLAY_COOKIE).is_none() {
        return Err(Stop::Reply(error(StatusCode::UNAUTHORIZED, "sign_in_required")));
    }
    let reader = reader(api, parts, !mine).await?;
    let accounts = accounts(api).await?;
    let entries = api.db(move |_| accounts.entries()).await?;
    let held = if entries.iter().any(|e| e.slot.is_some()) {
        let who = reader.clone();
        api.db(move |store| store.read(|db| vault::statuses(db, &who, now())))
            .await
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let mut connections = Vec::new();
    for entry in entries {
        let kept = entry
            .slot
            .and_then(|slot| held.iter().find(|s| s.kind == slot.kind && s.provider == slot.provider));
        let not_for = (entry.not_for)(&reader);
        let state = match (not_for, kept.map(|k| k.state.as_str())) {
            (Some(_), _) => "not_for_you".to_owned(),
            (None, Some("needs_relink" | "expired")) => "needs_sign_in".to_owned(),
            (None, _) => entry
                .connections
                .status(&reader)
                .await
                .map_or_else(|_| "unavailable".to_owned(), |s| s.wire().to_owned()),
        };
        let declared = entry.connections.declaration();
        connections.push(Connection {
            provider: entry.id,
            label: entry.label,
            domain: entry.domain,
            state,
            method: entry.method,
            last_used_at: kept.and_then(|k| k.last_used_at),
            credential: entry
                .slot
                .filter(|_| entry.method == "api_key")
                .map(|slot| format!("{}/{}", slot.kind, slot.provider)),
            tasks: declared.task_names(),
            cost: Some(entry.cost.unwrap_or(declared.cost)),
            data_handling: Some(entry.data_handling.unwrap_or(declared.data_handling)),
            reason: not_for,
            harness: entry.harness,
            monogram: declared.monogram,
        });
    }
    Ok(ok(&Connections {
        connections,
        sign_in_here: mine,
    }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Started {
    flow: String,
    authorize_url: String,
    domain: String,
    expires_at: i64,
    user_code: Option<String>,
}

impl From<wordperch_intelligence::providers::readers::Pending> for Started {
    fn from(pending: wordperch_intelligence::providers::readers::Pending) -> Self {
        Self {
            flow: pending.id,
            authorize_url: pending.authorize_url,
            domain: pending.domain,
            expires_at: pending.expires_at,
            user_code: pending.user_code,
        }
    }
}

#[derive(Serialize)]
struct Account {
    provider: &'static str,
    state: &'static str,
}

async fn begin(api: &Arc<Api>, parts: &Parts, provider: &str) -> Result<Response, Stop> {
    guarded(trusted(api, parts))?;
    let (reader, surface) = signer(api, parts).await?;
    let entry = entry(api, provider).await?;
    let pending = entry.connections.begin(&reader, surface).await?;
    Ok(ok(&Started::from(pending)))
}

/// The provider's one-time code, passed once to the reader's own sign-in. Never logged or echoed.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Code {
    code: String,
}

/// `POST /me/ai/{provider}/sign-in/{flow}`. A body that isn't a code goes to Kotlin, whose 400 is the reference.
async fn complete(api: &Arc<Api>, call: &mut Call, provider: &str, flow: &str) -> Result<Response, Stop> {
    guarded(trusted(api, &call.parts))?;
    let (reader, surface) = signer(api, &call.parts).await?;
    let entry = entry(api, provider).await?;
    id_in(flow, 16..=128, code(entry.id, "sign_in_invalid"))?;
    let input: Code = call.json(4096).await?;
    let status: AccountStatus = entry.connections.complete(&reader, surface, flow, &input.code).await?;
    Ok(ok(&Account {
        provider: entry.id,
        state: status.wire(),
    }))
}

async fn progress(api: &Arc<Api>, parts: &Parts, provider: &str, flow: &str) -> Result<Response, Stop> {
    let (reader, _) = signer(api, parts).await?;
    let entry = entry(api, provider).await?;
    Ok(ok(&Account {
        provider: entry.id,
        state: entry.connections.progress(&reader, flow),
    }))
}

async fn cancel(api: &Arc<Api>, parts: &Parts, provider: &str, flow: &str) -> Result<Response, Stop> {
    guarded(trusted(api, parts))?;
    let (reader, _) = signer(api, parts).await?;
    entry(api, provider).await?.connections.cancel_sign_in(&reader, flow);
    Ok(no_content())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Handoff {
    reference: String,
    expires_at: i64,
}

/// The QR code: made on any of the reader's devices, the TV included, for the reader who approved it.
async fn handoff(api: &Arc<Api>, parts: &Parts, provider: &str) -> Result<Response, Stop> {
    guarded(trusted(api, parts))?;
    let (reader, surface) = if cookie(&parts.headers, READER_COOKIE).is_some() {
        signer(api, parts).await?
    } else if cookie(&parts.headers, DISPLAY_COOKIE).is_some() {
        (reader(api, parts, true).await?, Surface::Tv)
    } else {
        return Err(Stop::Reply(error(StatusCode::UNAUTHORIZED, "sign_in_required")));
    };
    let reference = entry(api, provider).await?.connections.handoff(&reader, surface)?;
    Ok(ok(&Handoff {
        reference: reference.reference,
        expires_at: reference.expires_at,
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Redeem {
    reference: String,
}

async fn redeem(api: &Arc<Api>, call: &mut Call, provider: &str) -> Result<Response, Stop> {
    guarded(trusted(api, &call.parts))?;
    let (reader, surface) = signer(api, &call.parts).await?;
    let entry = entry(api, provider).await?;
    let input: Redeem = call.json(512).await?;
    let pending = entry.connections.redeem(&reader, surface, &input.reference).await?;
    Ok(ok(&Started::from(pending)))
}

#[derive(Serialize)]
struct Disconnected {
    provider: &'static str,
    removed: bool,
}

async fn disconnect(api: &Arc<Api>, parts: &Parts, provider: &str) -> Result<Response, Stop> {
    guarded(trusted(api, parts))?;
    let (reader, _) = signer(api, parts).await?;
    let entry = entry(api, provider).await?;
    let removed = entry.connections.disconnect(&reader).await?;
    Ok(ok(&Disconnected {
        provider: entry.id,
        removed,
    }))
}
