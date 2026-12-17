//! `POST /internal/prepare`: Kotlin's `prepareForGrant`, answered here once Kotlin's `originals` switch is set, so
//! that a book is prepared by one server only (#266). Kotlin calls it for everything that prepares a book and that
//! stays in Kotlin: opening a book's detail or a TV's book, the OPDS feed's originals, the chapter-summary job,
//! asking about a book, study plans, imports and the next book read ahead.
//!
//! It listens on its own loopback port, never on the public one, and needs the internal secret the front door gave
//! the Kotlin child, as Kotlin's own `/internal/` hooks do. Kotlin sends the grant it checked: the reader, the fence
//! of their key, and the session or paired TV it came from, or neither for a reader found without one (a job, an
//! app's key); an API key's chosen libraries narrow what is reached, as Kotlin's `keyLibraries` do. The answer is
//! the reading copy, or the failure Kotlin rethrows as its own: `reader` for a `ReaderFailure`, `library` for a
//! `LibraryFailure`, or `error` for a failure of the server's own. Kotlin never prepares the book itself.

use std::sync::Arc;

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse as _, Response};
use axum::routing::post;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use rusqlite::OptionalExtension as _;
use serde::Deserialize;
use serde_json::json;
use wordperch_accounts::reader::{Grant, active_connection};
use wordperch_accounts::{Error, upstream};

use crate::api::Api;
use crate::api::account::Stop;
use crate::api::catalog::Reader;

/// What Kotlin sends: the grant it checked and the book.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ask {
    reader: String,
    name: String,
    fence: String,
    session: Option<String>,
    display: Option<String>,
    key_libraries: Option<Vec<String>>,
    book: String,
    next: bool,
}

/// The internal router, for the loopback listener only.
pub(in crate::api) fn router(api: Arc<Api>, secret: String) -> Router {
    Router::new()
        .route("/internal/prepare", post(prepare))
        .with_state((api, Arc::new(secret)))
}

fn answer(status: StatusCode, value: &serde_json::Value) -> Response {
    (status, [("content-type", "application/json")], value.to_string()).into_response()
}

async fn prepare(State((api, secret)): State<(Arc<Api>, Arc<String>)>, headers: HeaderMap, body: Bytes) -> Response {
    let given = headers
        .get("x-wordperch-internal")
        .map(axum::http::HeaderValue::as_bytes);
    if !given.is_some_and(|g| constant_eq(g, secret.as_bytes())) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Ok(ask) = serde_json::from_slice::<Ask>(&body) else {
        return answer(StatusCode::BAD_REQUEST, &json!({ "error": "invalid_request" }));
    };
    let reader = match grant(&api, &ask).await {
        Ok(reader) => reader,
        Err(stop) => return failed(stop),
    };
    match super::prepare(&api, &reader, &ask.book, ask.next).await {
        Ok(copy) => answer(StatusCode::OK, &json!({ "copy": copy })),
        Err(stop) => failed(stop),
    }
}

fn constant_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0_u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn failed(stop: Stop) -> Response {
    let value = match stop {
        Stop::Fail(Error::Failure(code)) => json!({ "reader": code }),
        Stop::Library(code) => json!({ "library": code }),
        // The front door can't reach the library itself (no key, no client for its address): Kotlin never prepares
        // a book while `originals` is set, so this is the server's own failure.
        Stop::Forward => json!({ "error": "the front door can't reach the library" }),
        Stop::Fail(error) => json!({ "error": error.to_string() }),
        Stop::Reply(reply) => json!({ "error": format!("unexpected reply {}", reply.status()) }),
    };
    answer(StatusCode::OK, &value)
}

fn decode(value: Option<&String>) -> Result<Option<Vec<u8>>, Stop> {
    value
        .map(|v| {
            STANDARD
                .decode(v)
                .map_err(|_| Stop::Fail(Error::Internal("a malformed grant")))
        })
        .transpose()
}

fn verifier(bytes: Vec<u8>) -> Result<[u8; 32], Stop> {
    bytes
        .try_into()
        .map_err(|_| Stop::Fail(Error::Internal("a malformed verifier")))
}

/// The reader as Kotlin's grant names them, for the front door's own checks.
async fn grant(api: &Arc<Api>, ask: &Ask) -> Result<Reader, Stop> {
    let fence = decode(Some(&ask.fence))?.unwrap_or_default();
    let session = decode(ask.session.as_ref())?;
    let display = decode(ask.display.as_ref())?;
    let (id, name, keys) = (ask.reader.clone(), ask.name.clone(), ask.key_libraries.clone());
    let (digest, is_display, scheduled) = match (session, display) {
        (Some(session), _) => (verifier(session)?, false, false),
        (None, Some(display)) => (verifier(display)?, true, false),
        (None, None) => ([0; 32], false, true),
    };
    Ok(api
        .db(move |store| {
            store.read(|db| {
                let connection = active_connection(db)?.ok_or(Error::Failure("sign_in_required"))?;
                let grant = Grant {
                    id: id.clone(),
                    name,
                    digest,
                    fence: fence.clone(),
                    renew: false,
                    display: is_display,
                };
                let linked = if scheduled {
                    let mut linked = upstream::scheduled(db, &id, &connection)?;
                    linked.fence = fence;
                    linked
                } else {
                    upstream::of_grant(db, &grant)?
                };
                let device = if is_display {
                    db.query_row(
                        "SELECT id FROM display_device WHERE verifier=?",
                        [grant.digest.as_slice()],
                        |r| r.get(0),
                    )
                    .optional()?
                } else {
                    None
                };
                Ok(Reader {
                    grant,
                    linked,
                    connection,
                    device,
                    scheduled,
                    key_libraries: keys,
                })
            })
        })
        .await?)
}
