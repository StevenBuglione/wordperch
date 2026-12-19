mod tools;

use std::sync::Arc;
use wordperch_accounts_api::permissions::Permissions as _;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_mcp_api::json::JsonCalls as _;
use wordperch_mcp_api::rpc::Rpc as _;
use wordperch_mcp_api::tokens::Tokens as _;

use axum::body::{Body, Bytes, to_bytes};
use axum::extract::Request;
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use wordperch_mcp_api::json::Parsed;
use wordperch_mcp_api::rpc;
use wordperch_mcp_api::rpc::{Caller, Outcome, Reply};
use wordperch_mcp_api::tokens::AgentAccess;
use wordperch_store::now;

use super::Api;
use super::account::{Private, Stop, finish};
use super::support::private;
use crate::Services;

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
    let served = api.serves_library().await;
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
    let turn = S::McpTokens::turn_bearer(authorization).and_then(|t| api.turns.grant(t));
    let access = match (turn.is_some(), S::McpTokens::agent_bearer(authorization), served) {
        (false, Some(token), true) => agent_access(api, token).await?,
        _ => None,
    };
    let caller = match (&access, &turn) {
        _ if !served => return Ok(unauthorized()),
        (Some(access), _) if !access.permitted => return Ok(respond(403, Some(rpc::AI_OFF.to_owned()))),
        (Some(access), _) => Caller::Agent {
            allow_changes: access.allow_changes,
        },
        (None, Some(_)) => Caller::Turn,
        (None, None) => return Ok(unauthorized()),
    };
    let call = match S::McpRpc::handle(headers.version.as_deref(), too_large, parsed, caller) {
        Outcome::Reply(Reply { status, body }) => return Ok(respond(status, body)),
        Outcome::Call(call) => call,
    };
    let result = match (&access, &turn) {
        (Some(access), _) => tools::agent(api, access, &call).await?,
        (None, Some(grant)) => tools::turn::<S>(grant, &call),
        (None, None) => return Ok(unauthorized()),
    };
    let Reply { status, body } = S::McpRpc::answered(&call, &result);
    Ok(respond(status, body))
}

async fn agent_access<S: Services>(api: &Arc<Api<S>>, token: &str) -> Result<Option<AgentAccess>, Stop> {
    let token = token.to_owned();
    Ok(api
        .db(move |store| {
            store.write(|tx| match S::AccountsReader::active_connection(tx)? {
                Some(connection) => S::McpTokens::authenticate(tx, &token, &connection, now(), |principal| {
                    Ok(S::AccountsPermissions::read(tx, principal)?.intelligence)
                }),
                None => Ok(None),
            })
        })
        .await?)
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
mod tests {
    use super::*;

    #[test]
    fn routes_match_the_mcp_paths() {
        assert!(matches!(route(&Method::POST, "/mcp"), Some(Route::Post)));
        assert!(matches!(route(&Method::DELETE, "/mcp"), Some(Route::NotAllowed)));
        assert!(route(&Method::PUT, "/mcp").is_none());
        assert!(route(&Method::POST, "/mcp/").is_none());
    }
}
