//! The evidence writer (Kotlin `EvidenceWriter` behind `reading/ReadingRoutes.kt` and its paired-TV twins in
//! `display/DisplayRoutes.kt`): a device takes the reader's one writer lease on an edition, reports its reading in
//! numbered batches, and lets the lease go.
//!
//! A lease is a row (`reading_evidence_writer`) that holds only under the boot it was written in; both servers use the
//! front door's boot ID, so a lease taken through either one keeps the other's writers out. The browser's lease is its
//! session's; a TV's is its own pairing's, starting from the place's current revision.

use std::sync::Arc;

use axum::http::request::Parts;
use axum::response::Response;
use serde::{Deserialize, Serialize};
use wordperch_accounts::{Error, now_millis};
use wordperch_crypto::tokens::verifier;
use wordperch_domain::reading::evidence::ReadingBatch;
use wordperch_reading::{evidence, position};

use super::Api;
use super::account::{Call, Stop, early, ok, token, trusted, untrusted};
use super::book::{checked_edition, in_edition};
use super::catalog::reader;
use super::reading::private_no_content;
use super::tv::href_fits;
use wordperch_domain::reading::shared::is_uuid;

/// One route, by method and path, with its edition. `display` is the paired-TV twin.
#[derive(Debug, Clone)]
pub(super) enum Route {
    Start {
        display: bool,
        edition: String,
    },
    Batch {
        display: bool,
        edition: String,
    },
    Release {
        display: bool,
        edition: String,
        epoch: String,
    },
}

impl Route {
    /// Whether the route made its reply private before the step that may fail later: all but a TV's release.
    pub(super) const fn private_before(&self) -> bool {
        !matches!(self, Self::Release { display: true, .. })
    }
}

/// The action after `editions/{edition}/`.
pub(super) fn route(method: &axum::http::Method, display: bool, edition: &str, action: &str) -> Option<Route> {
    use axum::http::Method;
    let edition = edition.to_owned();
    Some(match (method, action) {
        (&Method::POST, "read-ranges/writer") => Route::Start { display, edition },
        (&Method::POST, "read-ranges") => Route::Batch { display, edition },
        (&Method::DELETE, action) => {
            let epoch = super::segment(action.strip_prefix("read-ranges/writer/")?)?;
            Route::Release {
                display,
                edition,
                epoch,
            }
        }
        _ => return None,
    })
}

/// Answers a route.
pub(super) async fn serve(api: &Arc<Api>, call: &mut Call, route: Route) -> Result<Response, Stop> {
    if api.config.boot.is_empty() {
        return Err(Stop::Unanswered);
    }
    match route {
        Route::Start { display, edition } => start(api, call, display, edition).await,
        Route::Batch { display, edition } => batch(api, call, display, edition).await,
        Route::Release {
            display,
            edition,
            epoch,
        } => release(api, &call.parts, display, edition, epoch).await,
    }
}

fn invalid() -> Stop {
    Stop::Fail(Error::Failure("invalid_reading_batch"))
}

/// The cookie: a TV's must be well formed (401) before its body is read. Each refusal so far is answered once.
async fn cookie(api: &Arc<Api>, parts: &Parts, display: bool) -> Result<Option<String>, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    early(token(api, parts, display).await)
}

/// `ReadingWriterInput`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StartBody {
    href: String,
    offset: i32,
    base_revision: i32,
}

/// `ReadingWriter`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Writer {
    epoch: String,
    expires_at: i64,
    offset: i32,
}

/// `POST …/read-ranges/writer`: the device takes the reader's writer lease on the edition. A TV starts from the
/// place's revision now, whatever it sent.
async fn start(api: &Arc<Api>, call: &mut Call, display: bool, edition: String) -> Result<Response, Stop> {
    let token = cookie(api, &call.parts, display).await?;
    let body: StartBody = call.json(2048, "invalid_reading_batch").await?;
    if !href_fits(&body.href) || (!display && body.base_revision < 0) {
        return early(Err(invalid()));
    }
    let tv = token.as_deref().filter(|_| display).map(verifier);
    let reader = reader(api, token, display).await?;
    checked_edition(api, &reader, &edition, false).await?;
    let grant = reader.grant.clone();
    let (boot, epoch) = (api.config.boot.clone(), wordperch_accounts::uuid()?);
    let lease = in_edition(api, &reader, move |db, user, _| {
        // `grant.session`, which a reader's script key has none of.
        let session = tv.map_or_else(|| grant.session(), Ok)?;
        let base_revision = if display {
            position::checkpoint(db, user, &edition)?.map_or(0, |c| c.revision)
        } else {
            body.base_revision
        };
        let start = evidence::Start {
            href: &body.href,
            offset: body.offset,
            base_revision,
        };
        evidence::start_writer(db, user, &session, &edition, start, now_millis(), &boot, &epoch)
    })
    .await?;
    Ok(ok(&Writer {
        epoch: lease.epoch,
        expires_at: lease.expires_at,
        offset: lease.offset,
    }))
}

/// `ReadingBatch`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct BatchBody {
    epoch: String,
    sequence: i32,
    end: i32,
    operation_id: String,
}

/// `ReadingAck`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Ack {
    sequence: i32,
    end: i32,
    expires_at: i64,
}

/// `POST …/read-ranges`: the next batch of the device's lease.
async fn batch(api: &Arc<Api>, call: &mut Call, display: bool, edition: String) -> Result<Response, Stop> {
    let token = cookie(api, &call.parts, display).await?;
    let body: BatchBody = call.json(2048, "invalid_reading_batch").await?;
    if !is_uuid(&body.epoch) || !is_uuid(&body.operation_id) || body.sequence <= 0 {
        return early(Err(invalid()));
    }
    let tv = token.as_deref().filter(|_| display).map(verifier);
    let reader = reader(api, token, display).await?;
    checked_edition(api, &reader, &edition, false).await?;
    let grant = reader.grant.clone();
    let boot = api.config.boot.clone();
    let batch = ReadingBatch {
        epoch: body.epoch,
        sequence: body.sequence,
        end: body.end,
        operation_id: body.operation_id,
    };
    let ack = in_edition(api, &reader, move |db, user, _| {
        let session = tv.map_or_else(|| grant.session(), Ok)?;
        evidence::acknowledge(db, user, &session, &edition, &batch, now_millis(), &boot)
    })
    .await?;
    Ok(ok(&Ack {
        sequence: ack.sequence,
        end: ack.end,
        expires_at: ack.expires_at,
    }))
}

/// `DELETE …/read-ranges/writer/{epoch}`: the device lets its lease go, if it holds it. Neither the book nor whether
/// the reader is still signed in the same way is checked; a TV's reply is made private only once it's done.
async fn release(
    api: &Arc<Api>,
    parts: &Parts,
    display: bool,
    edition: String,
    epoch: String,
) -> Result<Response, Stop> {
    let token = cookie(api, parts, display).await?;
    if !is_uuid(&epoch) {
        return early(Err(invalid()));
    }
    let tv = token.as_deref().filter(|_| display).map(verifier);
    let reader = reader(api, token, display).await?;
    let session = tv.map_or_else(|| reader.grant.session(), Ok)?;
    let user = reader.grant.id.clone();
    api.db(move |store| store.write(|tx| evidence::stop_writer(tx, &user, &session, &edition, &epoch)))
        .await?;
    Ok(private_no_content())
}
