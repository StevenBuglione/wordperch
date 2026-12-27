mod tools;

use std::sync::Arc;
use wordperch_accounts_api::upstream::Upstream as _;
use wordperch_mcp_api::json::JsonCalls as _;
use wordperch_mcp_api::rpc::Rpc as _;
use wordperch_mcp_api::tokens::Tokens as _;
use wordperch_mcp_api::tools::Offers;

use axum::body::{Body, Bytes, to_bytes};
use axum::extract::Request;
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use wordperch_mcp_api::json::Parsed;
use wordperch_mcp_api::rpc;
use wordperch_mcp_api::rpc::{Caller, Outcome, Reply};
use wordperch_mcp_api::tokens::{AgentAccess, Holder};
use wordperch_mcp_api::turn::TurnGrant;
use wordperch_permissions_api::{Permission, Through};
use wordperch_store::now;

use super::Api;
use super::account::{Private, Stop, finish};
use super::support::private;
use crate::Services;
use crate::api::access::person_may;
pub(super) use tools::{seen_in, visible};

#[derive(Debug, Clone)]
pub(super) enum Route {
    Post,
    NotAllowed,
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    if local != "/mcp" {
        return None;
    }
    match *method {
        Method::POST => Some(Route::Post),
        Method::GET | Method::DELETE => Some(Route::NotAllowed),
        _ => None,
    }
}

const MCP_PROTOCOL_VERSION: HeaderName = HeaderName::from_static("mcp-protocol-version");

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    if matches!(route, Route::NotAllowed) {
        let mut reply = respond(405, Some(rpc::POST_ONLY.to_owned()));
        reply
            .headers_mut()
            .insert(header::ALLOW, HeaderValue::from_static("POST"));
        return Ok(reply);
    }
    let (parts, body) = request.into_parts();
    let headers = Headers::read(&parts.headers);
    if let Some(origin) = &headers.origin
        && !S::McpRpc::same_site(origin, headers.host.as_deref())
    {
        return Ok(respond(403, Some(rpc::CROSS_SITE.to_owned())));
    }
    let served = api.serves_books().await;
    let bytes = to_bytes(body, rpc::MAX_BODY + 1).await.ok();
    let too_large = bytes.as_ref().is_none_or(|b| b.len() > rpc::MAX_BODY);
    let parsed = match &bytes {
        Some(b) if !too_large => S::McpJson::parse(b),
        _ => Parsed::NotJson,
    };
    let result = answer(api, served, &headers, too_large, &parsed).await;
    Ok(finish(Private::Before, result))
}

struct Headers {
    origin: Option<String>,
    host: Option<String>,
    version: Option<String>,
    authorization: Option<String>,
}

impl Headers {
    fn read(headers: &HeaderMap) -> Self {
        Self {
            origin: super::support::header(headers, header::ORIGIN),
            host: super::support::header(headers, header::HOST),
            version: super::support::header(headers, &MCP_PROTOCOL_VERSION),
            authorization: super::support::header(headers, header::AUTHORIZATION),
        }
    }
}

async fn answer<S: Services>(
    api: &Arc<Api<S>>,
    served: bool,
    headers: &Headers,
    too_large: bool,
    parsed: &Parsed,
) -> Result<Response, Stop> {
    let authorization = headers.authorization.as_deref().unwrap_or_default();
    let version = headers.version.as_deref();
    if let Some(grant) = turn_grant(api, authorization).await {
        let Reply { status, body } = turn_reply(api, &grant, version, too_large, parsed).await;
        return Ok(respond(status, body));
    }
    let access = match S::McpTokens::agent_bearer(authorization) {
        Some(token) if served => agent_access(api, token).await?,
        Some(_) | None => None,
    };
    let Some(access) = access else {
        return Ok(unauthorized());
    };
    if !access.permitted {
        return Ok(respond(403, Some(rpc::AI_OFF.to_owned())));
    }
    let caller = Caller::Agent {
        allow_changes: access.allow_changes,
    };
    let Reply { status, body } = match S::McpRpc::handle(version, too_large, parsed, caller) {
        Outcome::Reply(reply) => reply,
        Outcome::Call(call) => S::McpRpc::answered(&call, &tools::agent(api, &access, &call).await?),
    };
    Ok(respond(status, body))
}

async fn turn_grant<S: Services>(api: &Arc<Api<S>>, authorization: &str) -> Option<Arc<TurnGrant>> {
    let grant = api.turns.grant(S::McpTokens::turn_bearer(authorization)?)?;
    api.serves_books().await.then_some(grant)
}

async fn turn_reply<S: Services>(
    api: &Arc<Api<S>>,
    grant: &TurnGrant,
    version: Option<&str>,
    too_large: bool,
    parsed: &Parsed,
) -> Reply {
    let caller = Caller::Turn {
        offers: Offers {
            nothing: grant.budget.calls == 0,
            book: grant.book.is_some(),
            acts: grant.acts,
            chats: grant.chats,
            passage: grant.passage.is_some(),
            project: grant.project.is_some(),
            pages: grant.thread.is_some() || grant.live.is_some(),
            helpers: grant.helpers,
        },
        live: grant.live_tools(),
    };
    match S::McpRpc::handle(version, too_large, parsed, caller) {
        Outcome::Reply(reply) => reply,
        Outcome::Call(call) => S::McpRpc::answered(&call, &tools::turn(api, grant, &call).await),
    }
}

pub(in crate::api) async fn turn_answer<S: Services>(
    api: &Arc<Api<S>>,
    authorization: &str,
    body: &[u8],
) -> (u16, Option<String>) {
    let Some(grant) = turn_grant(api, authorization).await else {
        return (401, Some(rpc::UNAUTHORIZED.to_owned()));
    };
    let too_large = body.len() > rpc::MAX_BODY;
    let parsed = if too_large {
        Parsed::NotJson
    } else {
        S::McpJson::parse(body)
    };
    let Reply { status, body } = turn_reply(api, &grant, None, too_large, &parsed).await;
    (status, body)
}

async fn agent_access<S: Services>(api: &Arc<Api<S>>, token: &str) -> Result<Option<AgentAccess>, Stop> {
    let token = token.to_owned();
    Ok(api
        .db(move |store| {
            store.write(|tx| S::McpTokens::authenticate(tx, &token, now(), |principal| holder::<S>(tx, principal)))
        })
        .await?)
}

fn holder<S: Services>(db: &rusqlite::Connection, principal: &str) -> wordperch_store::Result<Holder> {
    if S::AccountsUpstream::sources_of(db, principal, now())?.is_empty() {
        return Ok(Holder::Gone);
    }
    let allowed = person_may::<S>(db, principal, Through::Agent, Permission::UseAi)?;
    Ok(if allowed { Holder::Allowed } else { Holder::WithoutAi })
}

fn unauthorized() -> Response {
    let mut reply = respond(401, Some(rpc::UNAUTHORIZED.to_owned()));
    reply
        .headers_mut()
        .insert(header::WWW_AUTHENTICATE, HeaderValue::from_static(rpc::REALM));
    reply
}

fn respond(status: u16, body: Option<String>) -> Response {
    let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let mut reply = match body {
        Some(body) => {
            let mut reply = (status, Body::from(Bytes::from(body))).into_response();
            reply.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static(if status == StatusCode::INTERNAL_SERVER_ERROR {
                    "text/plain; charset=UTF-8"
                } else {
                    "application/json"
                }),
            );
            reply
        }
        None => status.into_response(),
    };
    private(reply.headers_mut());
    reply
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;
