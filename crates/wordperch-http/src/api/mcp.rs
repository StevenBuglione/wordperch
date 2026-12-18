//! WordPerch's MCP server for readers' own agents (#109, Kotlin `mcp/Mcp.kt`) at `{base}/mcp`, answered as Kotlin
//! answers it: the protocol is `wordperch_mcp`'s, the library work behind each tool is [`tools`]'.
//!
//! **The other `Authorization` header Rust reads.** Kotlin's API-key check runs on every path but acts only on a
//! `wpk_` key, so a request here with no `Authorization`, or with a single one carrying an agent token (`Bearer
//! wpa_…`) or a chat turn's token (`Bearer wpt_…`) in Kotlin's form, never meets it and is answered here ([`admits`]).
//! Any other `Authorization` header still goes to Kotlin, as everywhere else.
//!
//! **The `agents` bucket**, 300 requests a minute for the installation, moves with the route: every request here
//! spends from Rust's before anything else, one handed to Kotlin included ([`count_for_kotlin`]); Kotlin's reply then
//! carries Rust's count (`limit::recount`), as Kotlin alone would count it.
//!
//! **What stays in Kotlin.** A body kotlinx would read in its own lenient way (`wordperch_mcp::json`), an `Origin`
//! or header Rust can't read as Java and Ktor do, and a tool argument kotlinx reads as a number its own way. Of the
//! tools, `get_book` and `get_reading_position` (Kotlin's book page, `bookDetail`, isn't in Rust yet); and, as for
//! every reader route, a borrowed book, a catalogue not ready yet and a book the catalogue doesn't list. Each goes to
//! Kotlin before anything is written for it. Chat turns' tokens are held here, but nothing mints one yet, so a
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

use super::account::{Call, Private, Stop, finish};
use super::support::private;
use super::{Api, limit};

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

/// No `Authorization`, or one that is an agent's or a turn's token in Kotlin's form.
pub(super) fn admits(headers: &HeaderMap) -> bool {
    let mut values = headers.get_all(header::AUTHORIZATION).iter();
    match (values.next(), values.next()) {
        (None, _) => true,
        (Some(value), None) => value
            .to_str()
            .is_ok_and(|v| agent_bearer(v).is_some() || turn_bearer(v).is_some()),
        _ => false,
    }
}

/// A request whose `Authorization` goes to Kotlin, counted first as Kotlin counts it: every request here spends
/// from `agents`, except one Kotlin's API-key check answers before its bucket (a first `Authorization` that is a
/// `wpk_` key in `ApiKeys.bearer`'s form).
pub(super) fn count_for_kotlin(bucket: &limit::Bucket, mut request: Request) -> Result<Response, Request> {
    if api_key(request.headers()) {
        return Err(request);
    }
    match bucket.spend() {
        limit::Spend::Refused(reply) => Ok(reply),
        limit::Spend::Allowed(headers) => {
            request.extensions_mut().insert(limit::Counted(headers));
            Err(request)
        }
    }
}

/// `ApiKeys.bearer` on the first `Authorization`: at most 200 characters, `Bearer ` in any case, then a `wpk_` key
/// once Kotlin's `trim` is done.
fn api_key(headers: &HeaderMap) -> bool {
    let Some(value) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) else {
        return false;
    };
    let Some(scheme) = value.get(..7).filter(|s| s.eq_ignore_ascii_case("bearer ")) else {
        return false;
    };
    let token = value[scheme.len()..].trim_matches(|c: char| c <= ' ');
    value.len() <= 200
        && token.len() == 47
        && token.starts_with("wpk_")
        && token[4..]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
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
    let Some(headers) = Headers::read(&parts.headers) else {
        return Err(Request::from_parts(parts, body));
    };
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

/// The headers Kotlin reads, when Rust reads them as Ktor does: one of each, in ASCII.
struct Headers {
    origin: Option<String>,
    host: Option<String>,
    version: Option<String>,
    authorization: Option<String>,
}

impl Headers {
    fn read(headers: &HeaderMap) -> Option<Self> {
        let one = |name: &HeaderName| -> Option<Option<String>> {
            let mut values = headers.get_all(name).iter();
            match (values.next(), values.next()) {
                (None, _) => Some(None),
                (Some(v), None) => v.to_str().ok().map(|v| Some(v.to_owned())),
                _ => None,
            }
        };
        Some(Self {
            origin: one(&header::ORIGIN)?,
            host: one(&header::HOST)?,
            version: one(&MCP_PROTOCOL_VERSION)?,
            authorization: one(&header::AUTHORIZATION)?,
        })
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
    Ok(respond(200, Some(rpc::answer(&call.id, &result))))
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

/// A private reply: `application/json`, or nothing at all for 202.
fn respond(status: u16, body: Option<String>) -> Response {
    let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let mut reply = match body {
        Some(body) => {
            let mut reply = (status, Body::from(Bytes::from(body))).into_response();
            reply
                .headers_mut()
                .insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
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

    fn with(values: &[&str]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for v in values {
            headers.append(header::AUTHORIZATION, HeaderValue::from_str(v).unwrap());
        }
        headers
    }

    #[test]
    fn routes_match_kotlins() {
        assert!(matches!(route(&Method::POST, "/mcp"), Some(Route::Post)));
        assert!(matches!(route(&Method::DELETE, "/mcp"), Some(Route::NotAllowed)));
        assert!(route(&Method::PUT, "/mcp").is_none());
        assert!(route(&Method::POST, "/mcp/").is_none());
    }

    #[test]
    fn only_agent_and_turn_tokens_are_answered() {
        let agent = format!("Bearer wpa_{}", "A".repeat(43));
        let turn = format!("bearer  wpt_{}", "B".repeat(43));
        assert!(admits(&with(&[])));
        assert!(admits(&with(&[&agent])));
        assert!(admits(&with(&[&turn])));
        assert!(!admits(&with(&[&agent, &agent])));
        assert!(!admits(&with(&["Basic d3A6eA=="])));
        assert!(!admits(&with(&[&format!("Bearer wpk_{}", "C".repeat(43))])));
    }

    #[test]
    fn api_keys_are_kotlins_before_the_bucket() {
        let key = "C".repeat(43);
        assert!(api_key(&with(&[&format!("Bearer wpk_{key}")])));
        assert!(api_key(&with(&[&format!("BEARER  wpk_{key} ")])));
        assert!(api_key(&with(&[&format!("Bearer wpk_{key}"), "Basic x"])));
        assert!(!api_key(&with(&["Basic x", &format!("Bearer wpk_{key}")])));
        assert!(!api_key(&with(&[&format!("Bearer wpk_{}", "C".repeat(42))])));
        assert!(!api_key(&with(&[&format!("Bearer wpk_{key}{}", " ".repeat(160))])));
        assert!(!api_key(&with(&[&format!("Bearer wpa_{key}")])));
        assert!(!api_key(&with(&[])));
    }

    #[test]
    fn kotlins_requests_are_counted() {
        let bucket = limit::Bucket::new(2, 60);
        let basic = || {
            Request::builder()
                .header(header::AUTHORIZATION, "Basic x")
                .body(Body::empty())
                .unwrap()
        };
        let handed = count_for_kotlin(&bucket, basic()).unwrap_err();
        assert!(handed.extensions().get::<limit::Counted>().is_some());
        let key = Request::builder()
            .header(header::AUTHORIZATION, format!("Bearer wpk_{}", "C".repeat(43)))
            .body(Body::empty())
            .unwrap();
        assert!(
            count_for_kotlin(&bucket, key)
                .unwrap_err()
                .extensions()
                .get::<limit::Counted>()
                .is_none()
        );
        count_for_kotlin(&bucket, basic()).unwrap_err();
        let refused = count_for_kotlin(&bucket, basic()).unwrap();
        assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);
    }
}
