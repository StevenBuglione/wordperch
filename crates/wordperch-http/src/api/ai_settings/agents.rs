//! Settings → AI agents: a reader's own MCP tokens (Kotlin `library/AgentTokens.kt`'s routes). Reader sessions only.
//! Making a token or letting one make changes needs the Intelligence permission; revoking one never does.

use std::sync::Arc;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::Response;
use wordperch_accounts::{now, reader as accounts};
use wordperch_domain::kotlin;
use wordperch_intelligence::agent_tokens::{self, Change, Input};

use crate::api::Api;
use crate::api::account::{Call, Private, Stop, early, library, no_content, ok, trusted, untrusted};
use crate::api::edition::permitted;
use crate::api::support::{cookie, private_json};

const READER_COOKIE: &str = "wordperch-reader";

type Answer = (Private, Result<Response, Stop>);

/// `principal()`: the library must be served, then the reader's session (`principalOf`). A script's key goes to Kotlin.
async fn principal(api: &Arc<Api>, parts: &Parts) -> Result<String, Stop> {
    library(api).await?;
    let token = cookie(&parts.headers, READER_COOKIE).map(str::to_owned);
    if token
        .as_deref()
        .is_some_and(|t| t.starts_with(wordperch_crypto::tokens::API_KEY_PREFIX))
    {
        return Err(Stop::Forward);
    }
    let grant = api
        .db(move |store| accounts::signed_in(store, token.as_deref(), false, now()))
        .await?;
    Ok(grant.id)
}

/// A token's ID, at most 64 characters, before anything is read.
fn token_id(id: &str) -> Result<(), Stop> {
    early(if kotlin::utf16_len(id) <= 64 {
        Ok(())
    } else {
        Err(Stop::Fail(wordperch_accounts::Error::Failure("agent_token_not_found")))
    })
}

/// `GET /me/agents`.
pub(super) async fn list(api: &Arc<Api>, parts: &Parts) -> Answer {
    let answer = async {
        let principal = early(principal(api, parts).await)?;
        let list = api
            .db(move |store| store.read(|db| agent_tokens::list(db, &principal)))
            .await?;
        Ok(ok(&list))
    };
    (Private::Before, answer.await)
}

/// `POST /me/agents`: the new token's secret is in this answer alone.
pub(super) async fn create(api: &Arc<Api>, call: &mut Call) -> Answer {
    let answer = async {
        permitted(api, &call.parts, |p| p.intelligence).await?;
        if !trusted(api, &call.parts) {
            return Err(untrusted());
        }
        let principal = early(principal(api, &call.parts).await)?;
        let input: Input = super::object(call, 1000, &[]).await?;
        let created = api
            .db(move |store| {
                store.write(|tx| agent_tokens::create(tx, &principal, &input.label, input.allow_changes, now()))
            })
            .await?;
        Ok(private_json(StatusCode::CREATED, &created))
    };
    (Private::Before, answer.await)
}

/// `PATCH /me/agents/{id}`: "Allow changes" on or off.
pub(super) async fn change(api: &Arc<Api>, call: &mut Call, id: String) -> Answer {
    let answer = async {
        permitted(api, &call.parts, |p| p.intelligence).await?;
        if !trusted(api, &call.parts) {
            return Err(untrusted());
        }
        let principal = early(principal(api, &call.parts).await)?;
        token_id(&id)?;
        let change: Change = super::object(call, 200, &[]).await?;
        let token = api
            .db(move |store| store.write(|tx| agent_tokens::allow_changes(tx, &principal, &id, change.allow_changes)))
            .await?;
        Ok(ok(&token))
    };
    (Private::Before, answer.await)
}

/// `DELETE /me/agents/{id}`: revoking one already revoked changes nothing.
pub(super) async fn revoke(api: &Arc<Api>, parts: &Parts, id: String) -> Answer {
    let answer = async {
        if !trusted(api, parts) {
            return Err(untrusted());
        }
        let principal = principal(api, parts).await?;
        token_id(&id)?;
        api.db(move |store| store.write(|tx| agent_tokens::revoke(tx, &principal, &id, now())))
            .await?;
        Ok(no_content())
    };
    (Private::After, answer.await)
}
