use std::sync::Arc;
use wordperch_accounts_api::reading_apps::ReadingApps as _;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use serde::Deserialize;
use wordperch_store::Error;

use super::Api;
use super::account::{Call, Private, Stop, early, finish, id_in, no_content, ok, token, trusted, untrusted};
use super::support::private_json;
use crate::Services;

#[derive(Debug, Clone)]
pub(super) enum Route {
    List,
    Create,
    Revoke(String),
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    match (method, local) {
        (&Method::GET, "me/reading-apps") => Some(Route::List),
        (&Method::POST, "me/reading-apps") => Some(Route::Create),
        (&Method::DELETE, id) => Some(Route::Revoke(super::segment(id.strip_prefix("me/reading-apps/")?)?)),
        _ => None,
    }
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let (private, result) = match route {
        Route::List => (Private::After, list(api, &call.parts).await),
        Route::Create => (Private::Before, create(api, &mut call).await),
        Route::Revoke(id) => (Private::After, revoke(api, &call.parts, id).await),
    };
    Ok(finish(private, result))
}

async fn principal<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<String, Stop> {
    let token = token(api, parts, false).await?;
    match super::catalog::reader(api, token, false).await {
        Ok(reader) => Ok(reader.grant.id),
        Err(Stop::Fail(Error::Failure(_))) => Err(Stop::Fail(Error::Failure("sign_in_required"))),
        Err(other) => Err(other),
    }
}

async fn list<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let principal = principal(api, parts).await?;
    let list = api
        .db(move |store| store.read(|db| S::AccountsReadingApps::list(db, &principal)))
        .await?;
    Ok(ok(&list))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    label: String,
}

async fn create<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let principal = early(principal(api, &call.parts).await)?;
    let input: Input = call.json(1_000, "invalid_reading_app").await?;
    let created = api
        .db(move |store| {
            store.write(|tx| S::AccountsReadingApps::create(tx, &principal, &input.label, wordperch_store::now()))
        })
        .await?;
    Ok(private_json(StatusCode::CREATED, &created))
}

async fn revoke<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let principal = principal(api, parts).await?;
    id_in(&id, 0..=64, "reading_app_not_found")?;
    api.db(move |store| store.write(|tx| S::AccountsReadingApps::revoke(tx, &principal, &id, wordperch_store::now())))
        .await?;
    Ok(no_content())
}
