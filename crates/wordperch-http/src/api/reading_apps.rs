//! Passwords for other reading apps (Kotlin `readingAppRoutes` in `library/ReadingApps.kt`): the reader lists, makes
//! and revokes the passwords their OPDS apps sign in with.

use std::sync::Arc;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use serde::Deserialize;
use wordperch_accounts::{Error, reading_apps};

use super::Api;
use super::account::{Call, Private, Stop, early, finish, id_in, no_content, ok, token, trusted, untrusted};
use super::support::private_json;

/// One route, by method and path.
#[derive(Debug, Clone)]
pub(super) enum Route {
    List,
    Create,
    Revoke(String),
}

/// `local` is the path after `/api/v2/`.
pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    match (method, local) {
        (&Method::GET, "me/reading-apps") => Some(Route::List),
        (&Method::POST, "me/reading-apps") => Some(Route::Create),
        (&Method::DELETE, id) => Some(Route::Revoke(super::segment(id.strip_prefix("me/reading-apps/")?)?)),
        _ => None,
    }
}

/// Answers a route, or gives the request back unanswered (`Api::fallback` answers Ktor's bare 500).
pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let (private, result) = match route {
        Route::List => (Private::After, list(api, &call.parts).await),
        Route::Create => (Private::Before, create(api, &mut call).await),
        Route::Revoke(id) => (Private::After, revoke(api, &call.parts, id).await),
    };
    finish(call, private, result)
}

/// The library, then the reader the cookie signs in (renewing their session): any refusal of theirs is
/// `sign_in_required` (Kotlin's `principalOf`).
async fn principal(api: &Arc<Api>, parts: &Parts) -> Result<String, Stop> {
    let token = token(api, parts, false).await?;
    match super::catalog::reader(api, token, false).await {
        Ok(reader) => Ok(reader.grant.id),
        Err(Stop::Fail(Error::Failure(_))) => Err(Stop::Fail(Error::Failure("sign_in_required"))),
        Err(other) => Err(other),
    }
}

async fn list(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
    let principal = principal(api, parts).await?;
    let list = api
        .db(move |store| store.read(|db| reading_apps::list(db, &principal)))
        .await?;
    Ok(ok(&list))
}

/// `ReadingAppInput`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    label: String,
}

/// A new password, 201. Its own refusals come once the reply is private.
async fn create(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let principal = early(principal(api, &call.parts).await)?;
    let input: Input = call.json(1_000, "invalid_reading_app").await?;
    let created = api
        .db(move |store| {
            store.write(|tx| reading_apps::create(tx, &principal, &input.label, wordperch_accounts::now()))
        })
        .await?;
    Ok(private_json(StatusCode::CREATED, &created))
}

/// Revoking one, 204 and not private.
async fn revoke(api: &Arc<Api>, parts: &Parts, id: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let principal = principal(api, parts).await?;
    id_in(&id, 0..=64, "reading_app_not_found")?;
    api.db(move |store| store.write(|tx| reading_apps::revoke(tx, &principal, &id, wordperch_accounts::now())))
        .await?;
    Ok(no_content())
}
