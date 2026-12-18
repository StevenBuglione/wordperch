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
use wordperch_accounts::{Error, now, reader as accounts};
use wordperch_intelligence::settings::{self, Change};
use wordperch_intelligence::usage;

use crate::api::Api;
use crate::api::account::{Call, Private, Stop, ok, owner, trusted, untrusted};
use crate::api::support::{cookie, error, failure};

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

/// The reader session the owner turns ChatGPT through Codex on from (`setup.active?.readerId` on the reader cookie,
/// a reader's script key in it acting as its reader), or `None` when there is none.
async fn operator(api: &Arc<Api>, parts: &Parts) -> Result<Option<String>, Stop> {
    match api.library_served().await {
        None => return Err(Stop::Forward),
        Some(false) => return Ok(None),
        Some(true) => {}
    }
    let token = cookie(&parts.headers, READER_COOKIE).map(str::to_owned);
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
    let names_open_code = body.reader_open_code.is_some();
    let refused_voice = body.codex_voice == Some(true)
        && body.codex_operator != Some(true)
        && (body.codex_operator == Some(false)
            || api.db(|store| store.read(settings::codex_operator)).await?.is_none());
    if refused_voice {
        return Err(conflict("codex_voice_operator_required"));
    }
    let applied = api
        .db(move |store| store.write(|tx| settings::write(tx, &body, reader.as_deref(), now())))
        .await?;
    if !applied {
        return Err(Stop::Reply(error(StatusCode::BAD_REQUEST, "invalid_settings")));
    }
    if names_open_code {
        api.upstream.invalidate(&json!({ "scopes": ["accounts"] })).await;
        // Kotlin rebuilds readers' routes from what was just written, and its exception answers a route it can't
        // build (OpenRouter's own router named as the free model, a refused address), before the reply is private;
        // the change stays written.
        let after = api.db(|store| store.read(settings::reader_open_code)).await?;
        if let Some(refused) = api.config.ai.open_code_refusal(&after) {
            return Err(Stop::Reply(failure(&Error::Unhandled(refused.to_owned()))));
        }
    }
    Ok(ok(&current(api).await?))
}
