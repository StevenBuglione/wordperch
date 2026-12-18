//! Readers' and the owner's AI settings that run nothing (M8 slice 2): a book kept private, model receipts and totals
//! with a receipt's "Check again" against OpenRouter's record, spending consents, the credential vault, agent tokens,
//! the owner's totals per reader and `GET`/`PUT /admin/settings` (Kotlin `assistant/AssistantRoutes.kt`,
//! `providers/AiConsentRoutes.kt`, `vault/VaultRoutes.kt`, `library/AgentTokens.kt`, `auth/SignInRoutes.kt` and
//! `admin/AdminRoutes.kt`).
//!
//! While a local model is configured, Kotlin keeps every Intelligence route, these included. Kotlin keeps readers' AI
//! routes in memory (S19): after Rust changes readers' OpenCode it asks Kotlin to rebuild them (hook `accounts`), and
//! Rust reads the settings again on every request.

mod admin;
mod agents;
mod receipts;
mod vault;

use std::sync::Arc;

use axum::extract::Request;
use axum::http::Method;
use axum::response::Response;

use serde::de::DeserializeOwned;
use serde_json::Value;

use super::Api;
use super::account::{Call, Stop, finish};

/// One route, by method and path, with its path parameters.
#[derive(Debug, Clone)]
pub(super) enum Route {
    BookPrivacy(String),
    Usage,
    Receipt(String),
    Resolve(String),
    Consent { provider: String },
    AdminUsage,
    Settings,
    ChangeSettings,
    Credentials { display: bool },
    Link { kind: String, provider: String },
    Unlink(String),
    Agents,
    CreateAgent,
    ChangeAgent(String),
    RevokeAgent(String),
}

/// `local` is the path after `/api/v2/`.
pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    match (method, local) {
        (&Method::GET, "me/intelligence/usage") => return Some(Route::Usage),
        (&Method::GET, "admin/intelligence/usage") => return Some(Route::AdminUsage),
        (&Method::GET, "admin/settings") => return Some(Route::Settings),
        (&Method::PUT, "admin/settings") => return Some(Route::ChangeSettings),
        (&Method::GET, "me/credentials") => return Some(Route::Credentials { display: false }),
        (&Method::GET, "display/me/credentials") => return Some(Route::Credentials { display: true }),
        (&Method::GET, "me/agents") => return Some(Route::Agents),
        (&Method::POST, "me/agents") => return Some(Route::CreateAgent),
        _ => {}
    }
    if let Some(id) = local.strip_prefix("me/intelligence/usage/") {
        let id = super::segment(id)?;
        return match *method {
            Method::GET => Some(Route::Receipt(id)),
            Method::PUT => Some(Route::Resolve(id)),
            _ => None,
        };
    }
    if let Some(book) = local
        .strip_prefix("me/books/")
        .and_then(|r| r.strip_suffix("/intelligence"))
    {
        return (method == Method::PUT).then(|| super::segment(book).map(Route::BookPrivacy))?;
    }
    if let Some(provider) = local.strip_prefix("me/ai/").and_then(|r| r.strip_suffix("/consent")) {
        let provider = super::segment(provider)?;
        return matches!(*method, Method::GET | Method::PUT | Method::DELETE).then_some(Route::Consent { provider });
    }
    if let Some(rest) = local.strip_prefix("me/credentials/") {
        return match (method, rest.split_once('/')) {
            (&Method::PUT, Some((kind, provider))) => Some(Route::Link {
                kind: super::segment(kind)?,
                provider: super::segment(provider)?,
            }),
            (&Method::DELETE, None) => Some(Route::Unlink(super::segment(rest)?)),
            _ => None,
        };
    }
    let id = super::segment(local.strip_prefix("me/agents/")?)?;
    match *method {
        Method::PATCH => Some(Route::ChangeAgent(id)),
        Method::DELETE => Some(Route::RevokeAgent(id)),
        _ => None,
    }
}

/// Answers a route, or gives the request back for Kotlin.
pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    if api.config.local_model {
        return Err(call.back());
    }
    let (private, result) = match route {
        Route::BookPrivacy(book) => receipts::book_privacy(api, &mut call, book).await,
        Route::Usage => receipts::usage(api, &call.parts).await,
        Route::Receipt(id) => receipts::receipt(api, &call.parts, id).await,
        Route::Resolve(id) => receipts::resolve(api, &mut call, id).await,
        Route::Consent { provider } => receipts::consent(api, &mut call, provider).await,
        Route::AdminUsage => admin::usage(api, &call.parts).await,
        Route::Settings => admin::settings(api, &call.parts).await,
        Route::ChangeSettings => admin::change(api, &mut call).await,
        Route::Credentials { display } => vault::list(api, &call.parts, display).await,
        Route::Link { kind, provider } => vault::link(api, &mut call, &kind, &provider).await,
        Route::Unlink(handle) => vault::unlink(api, &call.parts, handle).await,
        Route::Agents => agents::list(api, &call.parts).await,
        Route::CreateAgent => agents::create(api, &mut call).await,
        Route::ChangeAgent(id) => agents::change(api, &mut call, id).await,
        Route::RevokeAgent(id) => agents::revoke(api, &call.parts, id).await,
    };
    finish(call, private, result)
}

/// A body read as `T` only when it is a JSON object, and each of `nested` in it an object or null: serde also reads a
/// struct from an array, which Kotlin's reader refuses, so Kotlin answers that.
async fn object<T: DeserializeOwned>(call: &mut Call, maximum: usize, nested: &[&str]) -> Result<T, Stop> {
    let value: Value = call.json(maximum).await?;
    let objects = value.as_object().is_some_and(|fields| {
        nested
            .iter()
            .all(|name| fields.get(*name).is_none_or(|v| v.is_object() || v.is_null()))
    });
    if !objects {
        return Err(Stop::Forward);
    }
    call.json(maximum).await
}
