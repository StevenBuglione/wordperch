#[cfg(test)]
mod tests;

use std::sync::Arc;

use axum::extract::Request;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use serde::Deserialize;
use wordperch_accounts_api::agent_requests::{Decision, LONGEST_ACCESS_DAYS};
use wordperch_accounts_api::keys::{Input, Keys as _};
use wordperch_contract::types as t;
use wordperch_core::utf16;
use wordperch_store::Error;

use super::Api;
use super::support::{body, error, failure, private_json, text};
use crate::Services;

const INVALID: &str = "invalid_agent_request";
const LONGEST_NAME: usize = 60;

#[derive(Debug, Clone)]
pub(super) enum Route {
    Ask,
    Exchange(String),
    Review,
    Approve(String),
    Refuse(String),
}

pub(super) fn route(local: &str) -> Option<Route> {
    match local {
        "agent-requests" => return Some(Route::Ask),
        "admin/agent-requests/review" => return Some(Route::Review),
        _ => {}
    }
    if let Some(id) = local
        .strip_prefix("agent-requests/")
        .and_then(|rest| rest.strip_suffix("/exchange"))
    {
        return super::segment(id).map(Route::Exchange);
    }
    let (id, action) = local.strip_prefix("admin/agent-requests/")?.split_once('/')?;
    let id = super::segment(id)?;
    match action {
        "approve" => Some(Route::Approve(id)),
        "refuse" => Some(Route::Refuse(id)),
        _ => None,
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ask {
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Exchange {
    proof: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Code {
    code: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Approval {
    code: String,
    expires_in_days: i32,
}

fn refused(code: &'static str) -> Response {
    failure(&Error::Failure(code))
}

async fn input<T: for<'de> Deserialize<'de>>(request: Request) -> Result<T, Response> {
    let bytes = body(request, 2048).await?;
    serde_json::from_str(text(&bytes)?).map_err(|_| error(StatusCode::BAD_REQUEST, INVALID))
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Response {
    let origin = request.headers().get(header::ORIGIN).and_then(|v| v.to_str().ok());
    if !api.trusted(origin) {
        return error(StatusCode::FORBIDDEN, "untrusted_origin");
    }
    let answered = match route {
        Route::Ask => ask(api, request).await,
        Route::Exchange(id) => exchange(api, request, &id).await,
        Route::Review => review(api, request).await,
        Route::Approve(id) => approve(api, request, &id).await,
        Route::Refuse(id) => refuse(api, request, &id).await,
    };
    answered.unwrap_or_else(|refusal| refusal)
}

async fn ask<S: Services>(api: &Arc<Api<S>>, request: Request) -> Result<Response, Response> {
    let asked: Ask = input(request).await?;
    let name = utf16::trim(&asked.name).to_owned();
    if !(1..=LONGEST_NAME).contains(&utf16::utf16_len(&name)) || name.chars().any(utf16::is_iso_control) {
        return Err(refused(INVALID));
    }
    let id = wordperch_store::uuid().map_err(|e| failure(&e))?;
    let offer = api
        .agent_requests
        .ask(id, name, wordperch_store::now())
        .map_err(refused)?;
    Ok(private_json(
        StatusCode::CREATED,
        &t::AgentOffer {
            id: offer.id,
            code: offer.code,
            proof: offer.proof,
            expires_at: offer.expires_at,
        },
    ))
}

async fn review<S: Services>(api: &Arc<Api<S>>, request: Request) -> Result<Response, Response> {
    let given: Code = input(request).await?;
    let asking = api
        .agent_requests
        .inspect(&given.code, wordperch_store::now())
        .map_err(refused)?;
    Ok(private_json(
        StatusCode::OK,
        &t::AgentRequest {
            id: asking.id,
            name: asking.name,
            expires_at: asking.expires_at,
        },
    ))
}

async fn approve<S: Services>(api: &Arc<Api<S>>, request: Request, id: &str) -> Result<Response, Response> {
    let given: Approval = input(request).await?;
    let days = given.expires_in_days;
    if !(1..=LONGEST_ACCESS_DAYS).contains(&days) {
        return Err(refused(INVALID));
    }
    decide(api, id, &given.code, Decision::Allowed { days })
}

async fn refuse<S: Services>(api: &Arc<Api<S>>, request: Request, id: &str) -> Result<Response, Response> {
    let given: Code = input(request).await?;
    decide(api, id, &given.code, Decision::Refused)
}

fn decide<S: Services>(api: &Arc<Api<S>>, id: &str, code: &str, decision: Decision) -> Result<Response, Response> {
    api.agent_requests
        .decide(id, code, decision, wordperch_store::now())
        .map_err(refused)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn exchange<S: Services>(api: &Arc<Api<S>>, request: Request, id: &str) -> Result<Response, Response> {
    let given: Exchange = input(request).await?;
    let granted = api
        .agent_requests
        .take(id, &given.proof, wordperch_store::now())
        .map_err(refused)?;
    let key = Input {
        label: granted.name,
        scopes: vec!["admin".to_owned()],
        libraries: None,
        expires_in_days: Some(granted.days),
    };
    let created = api
        .db(move |store| store.write(|tx| S::AccountsKeys::create(tx, None, &key, wordperch_store::now())))
        .await
        .map_err(|e| failure(&e))?;
    Ok(private_json(StatusCode::OK, &created))
}
