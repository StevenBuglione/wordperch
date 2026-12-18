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

/// The internal router, for the loopback listener only: `/internal/prepare`, and `/internal/forget-study`
/// ([`forget_study`]).
pub(in crate::api) fn router(api: Arc<Api>, secret: String) -> Router {
    Router::new()
        .route("/internal/prepare", post(prepare))
        .route("/internal/forget-study", post(forget_study))
        .with_state((api, Arc::new(secret)))
}

/// Whether the request carries the internal secret.
fn authorized(headers: &HeaderMap, secret: &str) -> bool {
    headers
        .get("x-wordperch-internal")
        .is_some_and(|given| constant_eq(given.as_bytes(), secret.as_bytes()))
}

/// What Kotlin's deletes send (`RustStudy.Forget`): the reader, and the book, or none for all their study work.
#[derive(Debug, Deserialize)]
struct Forget {
    reader: String,
    book: Option<String>,
}

/// `POST /internal/forget-study` (#268, R8): Kotlin's `DELETE /me` and `DELETE /me/books/{id}` ask it, under
/// `intelligence-runs`, before they delete. The reader's tickets (about the book, or all) end, their drafts go and
/// the receipts of the tickets that ended are deleted (Kotlin then deletes the rest with the data), as Kotlin's `clearStudyMemory` does with its own. 204.
async fn forget_study(
    State((api, secret)): State<(Arc<Api>, Arc<String>)>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !authorized(&headers, &secret) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Ok(Forget { reader, book }) = serde_json::from_slice::<Forget>(&body) else {
        return answer(StatusCode::BAD_REQUEST, &json!({ "error": "invalid_request" }));
    };
    let removed = api.study.forget(&reader, book.as_deref());
    let deleted = api
        .db(move |store| store.write(|db| wordperch_intelligence::assistant::forget_operations(db, &reader, &removed)))
        .await;
    match deleted {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => answer(
            StatusCode::INTERNAL_SERVER_ERROR,
            &json!({ "error": error.to_string() }),
        ),
    }
}

fn answer(status: StatusCode, value: &serde_json::Value) -> Response {
    (status, [("content-type", "application/json")], value.to_string()).into_response()
}

async fn prepare(State((api, secret)): State<(Arc<Api>, Arc<String>)>, headers: HeaderMap, body: Bytes) -> Response {
    if !authorized(&headers, &secret) {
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
                    key: false,
                    key_libraries: None,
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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a failed step fails the test")]

    use std::path::Path;

    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt as _;
    use wordperch_domain::intelligence::study::{StudyDraft, StudyPage, StudyRequest};
    use wordperch_intelligence::study::operations::Plan;

    use super::*;
    use crate::api::{ApiConfig, Startup};
    use crate::proxy::Upstream;

    const SECRET: &str = "s3cret";

    fn migrated(state: &Path) {
        let db = rusqlite::Connection::open(state.join(wordperch_store::DATABASE_FILE)).unwrap();
        db.execute_batch(
            "CREATE TABLE flyway_schema_history(installed_rank INT PRIMARY KEY, version TEXT, success BOOLEAN NOT NULL);",
        )
        .unwrap();
        for migration in wordperch_store::migrations() {
            let sql = if migration.transactional {
                format!("BEGIN;\n{}\nCOMMIT;", migration.sql)
            } else {
                migration.sql.to_owned()
            };
            db.execute_batch(&sql).unwrap();
        }
        db.execute_batch(
            "INSERT INTO library_connection(id, generation, base_url) VALUES('c1', 1, 'http://kavita.test');
             INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('ann','c1',1,'Ann',x'01',1);
             INSERT INTO library_series(id) VALUES('b1');
             INSERT INTO library_series(id) VALUES('b2');",
        )
        .unwrap();
    }

    fn config(state: &Path) -> ApiConfig {
        ApiConfig {
            state: state.to_owned(),
            assets: state.join("assets"),
            backups: state.join("backups"),
            origins: Vec::new(),
            identity: wordperch_accounts::identity::Environment::read(&|_| None, &[], "", "", 8785).unwrap(),
            key_file: None,
            kavita_url: None,
            kavita_ca: None,
            admit_readers: false,
            catalog_syncs: false,
            catalog_page_size: 30,
            local_model: false,
            boot: "b".repeat(16),
            push: crate::PushOptions::read(&|_| None, "").unwrap(),
            push_round: std::time::Duration::from_secs(60),
            automation: crate::AutomationOptions::read(&|_| None),
            intelligence: crate::api::Intelligence::default(),
            ai: crate::AiOptions::default(),
            plugins: crate::api::Plugins::default(),
        }
    }

    /// A ticket about `book`, with its unfinished receipt, and a draft.
    fn studied(api: &Api, db: &rusqlite::Connection, n: u8, book: &str) {
        let id = format!("5eedd200-0000-4000-8000-00000000000{n}");
        let request = StudyRequest {
            operation_id: Some(id.clone()),
            ..StudyRequest::default()
        };
        let plan = Plan {
            preview: StudyPage::of("recap"),
            edition: "e1".into(),
            proof: "p".into(),
            account: None,
            dispatch: false,
            comparison_allowed: false,
            cost: None,
        };
        let (operations, cache) = api.study.parts();
        operations.prepare("ann", "s1", book, &request, &plan, 100).unwrap();
        cache.put(&format!("draft-{n}"), "ann", book, StudyDraft::default());
        db.execute(
            "INSERT INTO ai_operation(principal_id, id, book_id, task, model, destination, state, started_at)
             VALUES('ann', ?, ?, 'study', 'm', 'household', 'running', 100)",
            [id.as_str(), book],
        )
        .unwrap();
    }

    async fn forget(router: &Router, secret: &str, body: &str) -> StatusCode {
        let request = Request::post("/internal/forget-study")
            .header("x-wordperch-internal", secret)
            .body(Body::from(body.to_owned()))
            .unwrap();
        router.clone().oneshot(request).await.unwrap().status()
    }

    /// Kotlin's deletes forget the book's, then all, of a reader's tickets, drafts and their receipts here; only with
    /// the internal secret.
    #[tokio::test]
    async fn forgetting_study_ends_tickets_drafts_and_their_receipts() {
        let dir = tempfile::tempdir().unwrap();
        migrated(dir.path());
        let (_ready, waiting) = tokio::sync::watch::channel(false);
        let upstream = Upstream::new(9, waiting).with_internal_secret(SECRET);
        let api = Arc::new(Api::new(
            config(dir.path()),
            String::new(),
            upstream.clone(),
            Startup::default(),
        ));
        let router = api.internal().unwrap();
        let db = rusqlite::Connection::open(dir.path().join(wordperch_store::DATABASE_FILE)).unwrap();
        studied(&api, &db, 1, "b1");
        studied(&api, &db, 2, "b2");
        let rows = |db: &rusqlite::Connection| -> i64 {
            db.query_row("SELECT count(*) FROM ai_operation", [], |r| r.get(0))
                .unwrap()
        };

        assert_eq!(
            forget(&router, "wrong", r#"{"reader":"ann"}"#).await,
            StatusCode::NOT_FOUND
        );
        assert_eq!(forget(&router, SECRET, "{").await, StatusCode::BAD_REQUEST);
        assert_eq!(rows(&db), 2);

        assert_eq!(
            forget(&router, SECRET, r#"{"reader":"ann","book":"b1"}"#).await,
            StatusCode::NO_CONTENT
        );
        let (operations, cache) = api.study.parts();
        assert!(cache.get("draft-1").is_none());
        assert!(cache.get("draft-2").is_some());
        assert_eq!(rows(&db), 1);
        let left = operations.lookup("ann", "s1", "5eedd200-0000-4000-8000-000000000002", None, None, 100);
        assert!(left.unwrap().is_some());

        assert_eq!(
            forget(&router, SECRET, r#"{"reader":"ann"}"#).await,
            StatusCode::NO_CONTENT
        );
        assert!(cache.get("draft-2").is_none());
        assert_eq!(rows(&db), 0);
        assert_eq!(operations.invalidate("ann", None, None).len(), 0);
    }
}
