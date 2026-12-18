//! The server's answer to a request no route takes (#270, M10 slice S3b), as Ktor gives it: an empty 404 or 405
//! (no `Allow`), an empty 400 for the voice session without its upgrade headers, `Url decode failed for …` for a path
//! with a malformed escape, the 302 from `{base}` and `{base}/reader` to `{base}/reader/`, `/health/ready`, and a
//! web-reader file that isn't there. [`tree`] resolves the request against Kotlin's routing tree, frozen at M10, so a
//! route Kotlin had is never answered as a miss: one no handler here answered gets Ktor's bare 500. Only what Kotlin
//! answered without a route of its own is answered here.
//!
//! Kotlin's checks before routing come first, in its order: the script-key check, then the reader's permissions. A
//! route that is found then refuses a query it can't decode.
//!
//! **Paths Ktor reads another way.** Routing reads a path's decoded segments with the empty ones dropped, so
//! `/api/v2//me`, `//api/v2/me` and `/api/v2/m%65` are Kotlin's `GET /api/v2/me`, while its checks before routing read
//! the path as sent. [`Api::respell`] gives such a request the plain path, so whatever answers `/api/v2/me` answers
//! it, and keeps the path as sent ([`Respelled`]) for those checks and the key's use log.

mod permission;
mod tree;

use std::sync::Arc;

use axum::body::Body;
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse as _, Response};
use rusqlite::OptionalExtension as _;

use tree::{Answer, Resolved};
pub(crate) use tree::{Tree, decoded};

use super::account::Stop;
use super::support::{self, error};
use super::{Api, edition, script_keys};

/// The target a request was sent with, kept when [`Api::respell`] gave it the path Ktor's routing reads.
#[derive(Debug, Clone)]
pub(crate) struct Respelled(pub(crate) Uri);

impl Respelled {
    /// The path as sent, which Kotlin's checks before routing read: `request`'s own unless it was respelled.
    pub(crate) fn path(request: &Request) -> &str {
        Self::path_of(request.extensions(), request.uri())
    }

    pub(crate) fn path_of<'a>(extensions: &'a axum::http::Extensions, uri: &'a Uri) -> &'a str {
        extensions
            .get::<Self>()
            .map_or_else(|| uri.path(), |sent| sent.0.path())
    }
}

impl Api {
    /// `request` with the path Ktor's routing reads, when it spells a path Kotlin's tree has a route for another way;
    /// otherwise as it is.
    pub(crate) fn respell(&self, mut request: Request) -> Request {
        let path = request.uri().path();
        if !(path.contains('%') || path.contains("//")) || support::malformed_escape(path) {
            return request;
        }
        let plain = tree::plain(path);
        if plain == path
            || !matches!(
                self.routes.resolve(request.method(), path, request.headers()),
                Resolved::Found(_)
            )
        {
            return request;
        }
        let target = request
            .uri()
            .query()
            .map_or_else(|| plain.clone(), |query| format!("{plain}?{query}"));
        let Ok(uri) = target.parse::<Uri>() else {
            return request;
        };
        let sent = std::mem::replace(request.uri_mut(), uri);
        request.extensions_mut().insert(Respelled(sent));
        request
    }

    /// Answers `request` as Kotlin's routing did without a route of its own. The web reader's files were looked for
    /// first: a path below `/reader/` that is still here has none. A request for a route Kotlin had that no handler
    /// here answered gets Ktor's bare 500, as an exception no handler of Kotlin's took, and a warning names it.
    pub(crate) async fn fallback(self: &Arc<Self>, request: Request) -> Response {
        let path = request.uri().path();
        let malformed = support::malformed_escape(path);
        let resolved = if malformed {
            None
        } else {
            Some(self.routes.resolve(request.method(), path, request.headers()))
        };
        let query = crate::query::Query::of(request.uri()).is_err();
        if let Some(Resolved::Found(Answer::Kotlin)) = resolved {
            tracing::warn!(method = %request.method(), path = %request.uri().path(), "no handler answers this request");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
        let (request, key) = match script_keys::check(self, request).await {
            Ok(checked) => checked,
            Err(refusal) => return refusal,
        };
        let (parts, _) = request.into_parts();
        let reply = match self.permitted(&parts).await {
            Err(refusal) => refusal,
            Ok(()) => match resolved {
                None => undecodable_path(&parts),
                Some(Resolved::Missed(status)) => status.into_response(),
                Some(Resolved::Found(_)) if query => crate::query::refused(),
                Some(Resolved::Found(Answer::Redirect)) => redirect(&self.base),
                Some(Resolved::Found(Answer::Ready)) => self.ready().await,
                Some(Resolved::Found(_)) => StatusCode::NOT_FOUND.into_response(),
            },
        };
        script_keys::logged(self, key, reply)
    }

    /// Kotlin's `enforceReaderPermissions`: the reader must have the permission the path as sent needs (403).
    pub(super) async fn permitted(self: &Arc<Self>, parts: &Parts) -> Result<(), Response> {
        let path = Respelled::path_of(&parts.extensions, &parts.uri);
        let local = match path.strip_prefix(self.base.as_str()) {
            Some(local) if !self.base.is_empty() && local.starts_with('/') => local,
            _ => path,
        };
        let Some(allows) = permission::required(&parts.method, local) else {
            return Ok(());
        };
        match edition::checked(self, parts, allows).await {
            Ok(()) => Ok(()),
            Err(Stop::Reply(reply)) => Err(reply),
            Err(Stop::Fail(failure)) => Err(support::failure(&failure)),
            Err(Stop::Library(code)) => Err(support::library_failure(code)),
            Err(Stop::Unanswered) => Err(StatusCode::INTERNAL_SERVER_ERROR.into_response()),
        }
    }

    /// `GET /health/ready`: the installation's row can be read, else 503 `storage_unavailable`.
    async fn ready(self: &Arc<Self>) -> Response {
        let healthy = self
            .db(|store| {
                store.read(|db| {
                    Ok(db
                        .query_row("SELECT 1 FROM installation WHERE singleton=1", [], |_| Ok(()))
                        .optional()?
                        .is_some())
                })
            })
            .await;
        if healthy.unwrap_or(false) {
            crate::json(StatusCode::OK, r#"{"status":"ok"}"#.to_owned())
        } else {
            error(StatusCode::SERVICE_UNAVAILABLE, "storage_unavailable")
        }
    }
}

/// Whether the voice session's request has the headers Ktor's `webSocket` route selects on: `Connection: Upgrade` and
/// `Upgrade: websocket`, each the first such header, any case.
pub(super) fn upgrading(headers: &axum::http::HeaderMap) -> bool {
    tree::header(headers, "Connection", "Upgrade").is_some() && tree::header(headers, "Upgrade", "websocket").is_some()
}

/// Ktor's `BadRequestException` for a path `decodeURLPart` refuses, naming the request's whole target.
fn undecodable_path(parts: &Parts) -> Response {
    let target = parts
        .uri
        .path_and_query()
        .map_or_else(|| parts.uri.path(), |p| p.as_str());
    plain(StatusCode::BAD_REQUEST, &format!("Url decode failed for {target}"))
}

/// `respondRedirect`: 302, the location and nothing else.
fn redirect(base: &str) -> Response {
    let mut reply = StatusCode::FOUND.into_response();
    if let Ok(location) = HeaderValue::from_str(&format!("{base}/reader/")) {
        reply.headers_mut().insert(header::LOCATION, location);
    }
    reply
}

/// A message as Ktor's default handler writes it.
fn plain(status: StatusCode, message: &str) -> Response {
    let mut reply = (status, Body::from(message.to_owned())).into_response();
    reply.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=UTF-8"),
    );
    reply
}
