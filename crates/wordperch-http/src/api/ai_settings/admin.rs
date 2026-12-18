//! The owner's totals per reader (`GET /admin/intelligence/usage`) and server-wide choices (`GET`/`PUT
//! /admin/settings`, Kotlin `admin/AdminRoutes.kt` and `ServerSettings.kt`).
//!
//! A change to readers' OpenCode asks Kotlin to rebuild the AI routes it holds in memory (S19, hook `accounts`). If
//! Kotlin can't be reached the change stands, the owner gets their answer, and Kotlin offers the old routes until it
//! restarts or the next change reaches it; Rust's own routes read the settings again on every request.

use std::sync::Arc;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::Response;
use serde_json::json;
use wordperch_accounts::{now, reader as accounts};
use wordperch_intelligence::settings::{self, Change};
use wordperch_intelligence::usage;

use crate::api::Api;
use crate::api::account::{Call, Private, Stop, ok, owner, trusted, untrusted};
use crate::api::support::{cookie, error};

const READER_COOKIE: &str = "wordperch-reader";

type Answer = (Private, Result<Response, Stop>);

/// `GET /admin/intelligence/usage`: counts and reported costs per reader of the active library, never their own spend.
pub(super) async fn usage(api: &Arc<Api>, parts: &Parts) -> Answer {
    let answer = async {
        owner(api, parts).await?;
        let totals = api.db(|store| store.read(|db| usage::readers(db, now()))).await?;
        Ok(ok(&totals))
    };
    (Private::Before, answer.await)
}

async fn current(api: &Arc<Api>) -> Result<settings::Body, Stop> {
    let providers = api.config.ai.providers.clone();
    Ok(api
        .db(move |store| store.read(|db| settings::read(db, &providers)))
        .await?)
}

/// `GET /admin/settings`.
pub(super) async fn settings(api: &Arc<Api>, parts: &Parts) -> Answer {
    let answer = async {
        owner(api, parts).await?;
        Ok(ok(&current(api).await?))
    };
    (Private::Before, answer.await)
}

fn conflict(code: &str) -> Stop {
    Stop::Reply(error(StatusCode::CONFLICT, code))
}

/// The reader session the owner turns ChatGPT through Codex on from (`setup.active?.readerId`), or `None` when there
/// is none. A script's key goes to Kotlin, which checks keys.
async fn operator(api: &Arc<Api>, parts: &Parts) -> Result<Option<String>, Stop> {
    match api.library_served().await {
        None => return Err(Stop::Forward),
        Some(false) => return Ok(None),
        Some(true) => {}
    }
    let token = cookie(&parts.headers, READER_COOKIE).map(str::to_owned);
    if token
        .as_deref()
        .is_some_and(|t| t.starts_with(wordperch_crypto::tokens::API_KEY_PREFIX))
    {
        return Err(Stop::Forward);
    }
    let grant = api
        .db(move |store| accounts::signed_in(store, token.as_deref(), false, now()))
        .await;
    Ok(grant.ok().map(|g| g.id))
}

/// `PUT /admin/settings`, in Kotlin's order: the owner, the change, the environment's fixed OpenRouter route, the
/// operator's session, the voice's rule, then the values themselves.
pub(super) async fn change(api: &Arc<Api>, call: &mut Call) -> Answer {
    (Private::Before, change_settings(api, call).await)
}

async fn change_settings(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    owner(api, &call.parts).await?;
    let body: Change = super::object(call, 2048, &["readerOpenCode"]).await?;
    if body.reader_open_code.is_some() && api.config.ai.providers.openrouter.is_some() {
        return Err(conflict("reader_keys_fixed"));
    }
    let reader = if body.codex_operator == Some(true) {
        match operator(api, &call.parts).await? {
            Some(reader) => Some(reader),
            None => return Err(conflict("codex_operator_reader_required")),
        }
    } else {
        None
    };
    let (asked, names_open_code) = (body.clone(), body.reader_open_code.is_some());
    let refused_voice = asked.codex_voice == Some(true)
        && asked.codex_operator != Some(true)
        && (asked.codex_operator == Some(false)
            || api.db(|store| store.read(settings::codex_operator)).await?.is_none());
    if refused_voice {
        return Err(conflict("codex_voice_operator_required"));
    }
    // Kotlin rebuilds readers' routes from the new model and fails if OpenRouter's own router is named: Kotlin answers.
    let after = api
        .db(move |store| store.read(|db| settings::open_code_after(db, &asked)))
        .await?;
    if after.is_some_and(|o| {
        o.on && settings::is_free_model(&o.free_model) && !settings::route_model_allowed(&o.free_model)
    }) {
        return Err(Stop::Forward);
    }
    let applied = api
        .db(move |store| store.write(|tx| settings::write(tx, &body, reader.as_deref(), now())))
        .await?;
    if !applied {
        return Err(Stop::Reply(error(StatusCode::BAD_REQUEST, "invalid_settings")));
    }
    if names_open_code {
        api.upstream.invalidate(&json!({ "scopes": ["accounts"] })).await;
    }
    Ok(ok(&current(api).await?))
}
