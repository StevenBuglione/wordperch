//! WordPerch's MCP server for readers' own agents (#109, Kotlin `mcp/Mcp.kt`) at `{base}/mcp`, answered as Kotlin
//! answers it: the protocol is `wordperch_mcp`'s, the library work behind each tool is [`tools`]'.
//!
//! **`Authorization`** is read as Kotlin's `request.header` reads it, the first value as ISO-8859-1. Kotlin's API-key
//! check, before routing, acts only on a `wpk_` key (`script_keys`); any other value, a `Basic` one included, reaches
//! the route, which opens only for an agent token (`Bearer wpa_…`) or a chat turn's (`Bearer wpt_…`) and answers
//! anything else with its 401 and realm.
//!
//! **The `agents` bucket**, 300 requests a minute for the installation, moves with the route: every request here
//! spends from Rust's before anything else, one handed to Kotlin included; Kotlin's reply then carries Rust's count
//! (`limit::recount`), as Kotlin alone would count it.
//!
//! **What stays in Kotlin.** A body nested more than 256 deep (`wordperch_mcp::json`), which Rust's reader would
//! recurse through; and, as for every reader route, a borrowed book, which goes to Kotlin before anything is written
//! for it. A catalogue not ready yet is searched and listed live from Kavita, and a book the catalogue doesn't list is
//! checked with the library. Bodies, numbers and headers are otherwise read as kotlinx and Ktor read them. Chat
//! turns' tokens are held here, but nothing mints one yet, so a
//! `wpt_` token is refused as Kotlin refuses it.

mod tools;

use std::sync::Arc;

use axum::body::{Body, Bytes, to_bytes};
use axum::extract::Request;
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use wordperch_accounts::now;
use wordperch_mcp::json::{Parsed, parse};
use wordperch_mcp::rpc::{self, Caller, Outcome, Reply};
use wordperch_mcp::tokens::{AgentAccess, agent_bearer, authenticate, turn_bearer};

use super::Api;
use super::account::{Call, Private, Stop, finish};
use super::support::private;

/// `{base}/mcp`.
#[derive(Debug, Clone)]
pub(super) enum Route {
    Post,
    /// `GET` or `DELETE`: no event stream, no session to end.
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

/// Answers a route, or gives the request back for Kotlin.
pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
    if matches!(route, Route::NotAllowed) {
        let mut reply = respond(405, Some(rpc::POST_ONLY.to_owned()));
        reply
            .headers_mut()
            .insert(header::ALLOW, HeaderValue::from_static("POST"));
        return Ok(reply);
    }
    let (parts, body) = request.into_parts();
    let headers = Headers::read(&parts.headers);
    if let Some(origin) = &headers.origin {
        match rpc::same_site(origin, headers.host.as_deref()) {
            None => return Err(Request::from_parts(parts, body)),
            Some(false) => return Ok(respond(403, Some(rpc::CROSS_SITE.to_owned()))),
            Some(true) => {}
        }
    }
    let Some(served) = api.library_served().await else {
        return Err(Request::from_parts(parts, body));
    };
    let bytes = to_bytes(body, rpc::MAX_BODY + 1).await.ok();
    let too_large = bytes.as_ref().is_none_or(|b| b.len() > rpc::MAX_BODY);
    let parsed = match &bytes {
        Some(b) if !too_large => parse(b),
        _ => Parsed::NotJson,
    };
    let call = Call {
        parts,
        body: Body::from(bytes.clone().unwrap_or_default()),
    };
    if parsed == Parsed::Unsure {
        return Err(call.back());
    }
    let result = answer(api, served, &headers, too_large, &parsed).await;
    finish(call, Private::Before, result)
}

/// The headers Kotlin reads.
struct Headers {
    origin: Option<String>,
    host: Option<String>,
    version: Option<String>,
    authorization: Option<String>,
}

impl Headers {
    /// `request.header(name)` for each: the first value, as ISO-8859-1. A script's key in the first `Authorization`
    /// was checked before routing, as Kotlin's `enforceApiKeys` checks it.
    fn read(headers: &HeaderMap) -> Self {
        Self {
            origin: super::support::header(headers, header::ORIGIN),
            host: super::support::header(headers, header::HOST),
            version: super::support::header(headers, &MCP_PROTOCOL_VERSION),
            authorization: super::support::header(headers, header::AUTHORIZATION),
        }
    }
}

/// From the token check on, in Kotlin's order.
async fn answer(
    api: &Arc<Api>,
    served: bool,
    headers: &Headers,
    too_large: bool,
    parsed: &Parsed,
) -> Result<Response, Stop> {
    let authorization = headers.authorization.as_deref().unwrap_or_default();
    let turn = turn_bearer(authorization).and_then(|t| api.turns.grant(t));
    let access = match (turn.is_some(), agent_bearer(authorization), served) {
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
    let call = match rpc::handle(headers.version.as_deref(), too_large, parsed, caller) {
        Outcome::Reply(Reply { status, body }) => return Ok(respond(status, body)),
        Outcome::Call(call) => call,
    };
    let result = match (&access, &turn) {
        (Some(access), _) => tools::agent(api, access, &call).await?,
        (None, Some(grant)) => tools::turn(grant, &call),
        (None, None) => return Ok(unauthorized()),
    };
    let Reply { status, body } = rpc::answered(&call, &result);
    Ok(respond(status, body))
}

/// `library.agentAccess(token)`, in one transaction.
async fn agent_access(api: &Arc<Api>, token: &str) -> Result<Option<AgentAccess>, Stop> {
    let token = token.to_owned();
    Ok(api
        .db(move |store| {
            store.write(|tx| match wordperch_accounts::reader::active_connection(tx)? {
                Some(connection) => authenticate(tx, &token, &connection, now()),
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

/// A private reply: `application/json`, nothing at all for 202, or Ktor's plain text for the 500 of an exception.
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
    fn routes_match_kotlins() {
        assert!(matches!(route(&Method::POST, "/mcp"), Some(Route::Post)));
        assert!(matches!(route(&Method::DELETE, "/mcp"), Some(Route::NotAllowed)));
        assert!(route(&Method::PUT, "/mcp").is_none());
        assert!(route(&Method::POST, "/mcp/").is_none());
    }
}
