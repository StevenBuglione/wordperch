#![expect(clippy::disallowed_methods, reason = "this SQL moves into its domain crate")]

mod permission;
mod tree;

#[cfg(test)]
mod tests;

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
use crate::Services;

#[derive(Debug, Clone)]
pub(crate) struct Respelled(pub(crate) Uri);

impl Respelled {
    pub(crate) fn path(request: &Request) -> &str {
        Self::path_of(request.extensions(), request.uri())
    }

    pub(crate) fn path_of<'a>(extensions: &'a axum::http::Extensions, uri: &'a Uri) -> &'a str {
        extensions
            .get::<Self>()
            .map_or_else(|| uri.path(), |sent| sent.0.path())
    }
}

impl<S: Services> Api<S> {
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

    pub(crate) async fn fallback(self: &Arc<Self>, request: Request) -> Response {
        let path = request.uri().path();
        let malformed = support::malformed_escape(path);
        let resolved = if malformed {
            None
        } else {
            Some(self.routes.resolve(request.method(), path, request.headers()))
        };
        let query = crate::query::Query::of(request.uri()).is_err();
        if let Some(Resolved::Found(Answer::Handled)) = resolved {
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
        }
    }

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

pub(super) fn upgrading(headers: &axum::http::HeaderMap) -> bool {
    tree::header(headers, "Connection", "Upgrade").is_some() && tree::header(headers, "Upgrade", "websocket").is_some()
}

fn undecodable_path(parts: &Parts) -> Response {
    let target = parts
        .uri
        .path_and_query()
        .map_or_else(|| parts.uri.path(), |p| p.as_str());
    plain(StatusCode::BAD_REQUEST, &format!("Url decode failed for {target}"))
}

fn redirect(base: &str) -> Response {
    let mut reply = StatusCode::FOUND.into_response();
    if let Ok(location) = HeaderValue::from_str(&format!("{base}/reader/")) {
        reply.headers_mut().insert(header::LOCATION, location);
    }
    reply
}

fn plain(status: StatusCode, message: &str) -> Response {
    let mut reply = (status, Body::from(message.to_owned())).into_response();
    reply.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=UTF-8"),
    );
    reply
}
