use std::sync::Arc;
use wordperch_reading_api::evidence::Evidence as _;
use wordperch_reading_api::position::Position as _;

use axum::http::request::Parts;
use axum::response::Response;
use serde::{Deserialize, Serialize};
use wordperch_core::reading::evidence::ReadingBatch;
use wordperch_crypto::tokens::verifier;
use wordperch_reading_api::evidence;
use wordperch_store::{Error, now_millis};

use super::Api;
use super::account::{Call, Stop, early, ok, token, trusted, untrusted};
use super::book::{checked_edition, in_edition};
use super::catalog::reader;
use super::reading::private_no_content;
use super::tv::href_fits;
use crate::Services;
use crate::api::access::Token;
use wordperch_core::reading::shared::is_uuid;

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
    pub(super) const fn private_before(&self) -> bool {
        !matches!(self, Self::Release { display: true, .. })
    }
}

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

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, call: &mut Call, route: Route) -> Result<Response, Stop> {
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

async fn cookie<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Option<Token>, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    early(token(api, parts, display).await)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StartBody {
    href: String,
    offset: i32,
    base_revision: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Writer {
    epoch: String,
    expires_at: i64,
    offset: i32,
}

async fn start<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    display: bool,
    edition: String,
) -> Result<Response, Stop> {
    let token = cookie(api, &call.parts, display).await?;
    let body: StartBody = call.json(2048, "invalid_reading_batch").await?;
    if !href_fits(&body.href) || (!display && body.base_revision < 0) {
        return early(Err(invalid()));
    }
    let tv = token.as_deref().filter(|_| display).map(verifier);
    let reader = reader(api, token, display).await?;
    checked_edition(api, &reader, &edition, false).await?;
    let grant = reader.grant.clone();
    let (boot, epoch) = (api.config.boot.clone(), wordperch_store::uuid()?);
    let lease = in_edition(api, &reader, move |db, user, _| {
        let session = tv.map_or_else(|| grant.session(), Ok)?;
        let base_revision = if display {
            S::ReadingPosition::checkpoint(db, user, &edition)?.map_or(0, |c| c.revision)
        } else {
            body.base_revision
        };
        let start = evidence::Start {
            href: &body.href,
            offset: body.offset,
            base_revision,
        };
        let writer = evidence::Writer {
            user,
            session: &session,
            edition: &edition,
        };
        S::ReadingEvidence::start_writer(db, writer, start, now_millis(), &boot, &epoch)
    })
    .await?;
    Ok(ok(&Writer {
        epoch: lease.epoch,
        expires_at: lease.expires_at,
        offset: lease.offset,
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct BatchBody {
    epoch: String,
    sequence: i32,
    end: i32,
    operation_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Ack {
    sequence: i32,
    end: i32,
    expires_at: i64,
}

async fn batch<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    display: bool,
    edition: String,
) -> Result<Response, Stop> {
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
        let writer = evidence::Writer {
            user,
            session: &session,
            edition: &edition,
        };
        S::ReadingEvidence::acknowledge(db, writer, &batch, now_millis(), &boot)
    })
    .await?;
    Ok(ok(&Ack {
        sequence: ack.sequence,
        end: ack.end,
        expires_at: ack.expires_at,
    }))
}

async fn release<S: Services>(
    api: &Arc<Api<S>>,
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
    api.db(move |store| store.write(|tx| S::ReadingEvidence::stop_writer(tx, &user, &session, &edition, &epoch)))
        .await?;
    Ok(private_no_content())
}
