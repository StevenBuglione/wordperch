use std::sync::Arc;
use wordperch_intelligence_api::gate::ledger::LedgerCalls as _;
use wordperch_study_api::Common as _;
use wordperch_study_api::jobs::Jobs as _;
use wordperch_study_api::notes::Notes as _;

use axum::body::Body;
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, header};
use axum::response::Response;
use serde::Deserialize;
use wordperch_core::reading::shared::is_uuid;
use wordperch_store::Error;
use wordperch_study_api::notes;

use super::account::{Call, Private, Stop, finish, library, ok, owner, token, trusted, untrusted};
use super::book::{checked_edition, in_edition};
use super::catalog::reader;
use super::edition::permitted;
use super::reading::{href, private_no_content};
use super::{Api, diagnostics};
use crate::Services;

#[derive(Debug, Clone)]
pub(super) enum Route {
    Models,
    Grants,
    ChangeGrant,
    Notes(String),
    SaveNote(String),
    History { edition: String, note: String },
    Revise { edition: String, note: String },
    Markdown { edition: String, note: String },
    LatestJob(String),
    Job { edition: String, id: String },
    CancelJob { edition: String, id: String },
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    match (method, local) {
        (&Method::GET, "admin/intelligence") => return Some(Route::Models),
        (&Method::GET, "admin/local-provider/grants") => return Some(Route::Grants),
        (&Method::PUT, grant) if grant.starts_with("admin/local-provider/grants/") => {
            super::segment(grant.strip_prefix("admin/local-provider/grants/")?)?;
            return Some(Route::ChangeGrant);
        }
        _ => {}
    }
    let (edition, action) = local.strip_prefix("editions/")?.split_once('/')?;
    let edition = super::segment(edition)?;
    Some(match (method, action) {
        (&Method::GET, "study-notes") => Route::Notes(edition),
        (&Method::POST, "study-notes") => Route::SaveNote(edition),
        (&Method::GET, "study-jobs") => Route::LatestJob(edition),
        (method, action) if action.starts_with("study-notes/") => {
            let (note, what) = action.strip_prefix("study-notes/")?.split_once('/')?;
            let note = super::segment(note)?;
            match (method, what) {
                (&Method::GET, "history") => Route::History { edition, note },
                (&Method::POST, "revisions") => Route::Revise { edition, note },
                (&Method::GET, "markdown") => Route::Markdown { edition, note },
                _ => return None,
            }
        }
        (method, action) if action.starts_with("study-jobs/") => {
            let id = super::segment(action.strip_prefix("study-jobs/")?)?;
            match *method {
                Method::GET => Route::Job { edition, id },
                Method::DELETE => Route::CancelJob { edition, id },
                _ => return None,
            }
        }
        _ => return None,
    })
}

pub(super) async fn serve<S: Services>(
    api: &Arc<Api<S>>,
    request: axum::extract::Request,
    route: Route,
) -> Result<Response, axum::extract::Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let (private, result) = match route {
        Route::Models => (Private::After, models(api, &call.parts).await),
        Route::Grants => (Private::Before, grants(api, &call.parts).await),
        Route::ChangeGrant => (Private::After, change_grant(api, &call.parts).await),
        route @ (Route::Notes(_)
        | Route::SaveNote(_)
        | Route::History { .. }
        | Route::Revise { .. }
        | Route::Markdown { .. }
        | Route::LatestJob(_)
        | Route::Job { .. }
        | Route::CancelJob { .. }) => (Private::After, edition_route(api, &mut call, route).await),
    };
    Ok(finish(private, result))
}

async fn models<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    super::account::owner_session(api, parts).await?;
    Ok(ok(&[(); 0]))
}

fn model(parts: &Parts) -> Option<String> {
    super::reading::param(parts, "model")
}

async fn grants<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    owner(api, parts).await?;
    super::account::early(library(api).await)?;
    match model(parts) {
        Some(_) => Err(Stop::Fail(Error::Failure("provider_not_found"))),
        None => Ok(ok(&[(); 0])),
    }
}

async fn change_grant<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    owner(api, parts).await?;
    library(api).await?;
    Err(Stop::Fail(Error::Failure(match model(parts) {
        Some(_) => "provider_not_found",
        None => "local_provider_unavailable",
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SaveBody {
    job_id: String,
}

fn refused(code: &'static str) -> Stop {
    Stop::Fail(Error::Failure(code))
}

fn note_id(note: &str) -> Result<(), Stop> {
    if is_uuid(note) {
        Ok(())
    } else {
        Err(refused("study_note_not_found"))
    }
}

fn job_id(id: &str) -> Result<(), Stop> {
    if is_uuid(id) {
        Ok(())
    } else {
        Err(refused("study_job_not_found"))
    }
}

async fn edition_route<S: Services>(api: &Arc<Api<S>>, call: &mut Call, route: Route) -> Result<Response, Stop> {
    permitted(api, &call.parts, |p| p.intelligence).await?;
    let change = matches!(
        route,
        Route::SaveNote(_) | Route::Revise { .. } | Route::CancelJob { .. }
    );
    if change && !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = token(api, &call.parts, false).await?;
    match route {
        Route::Notes(edition) => {
            let found = on_edition(api, token, edition, |db, user, e, _| S::StudyNotes::list(db, user, e)).await?;
            Ok(ok(&found))
        }
        Route::SaveNote(edition) => {
            let body: SaveBody = call.json(2048, "invalid_reading_batch").await?;
            if !is_uuid(&body.job_id) {
                return Err(refused("invalid_reading_batch"));
            }
            let note = on_edition(api, token, edition, move |db, user, e, now| {
                S::StudyNotes::save(db, user, e, &body.job_id, now)
            })
            .await?;
            Ok(ok(&note))
        }
        Route::History { edition, note } => {
            note_id(&note)?;
            let history = on_edition(api, token, edition, move |db, user, e, _| {
                S::StudyNotes::history(db, user, e, &note)
            })
            .await?;
            Ok(ok(&history))
        }
        Route::Revise { edition, note } => {
            let change: notes::Change = call.json(12_000, "invalid_study_note_change").await?;
            if !change.valid() {
                return Err(refused("invalid_study_note_change"));
            }
            note_id(&note)?;
            let changed = on_edition(api, token, edition, move |db, user, e, now| {
                S::StudyNotes::change(db, user, e, &note, &change, now)
            })
            .await?;
            Ok(ok(&changed))
        }
        Route::Markdown { edition, note } => {
            note_id(&note)?;
            let found = on_edition(api, token, edition, move |db, user, e, _| {
                S::StudyNotes::read(db, user, e, &note)
            })
            .await?;
            Ok(markdown::<S>(&found))
        }
        route @ (Route::Models
        | Route::Grants
        | Route::ChangeGrant
        | Route::LatestJob(_)
        | Route::Job { .. }
        | Route::CancelJob { .. }) => jobs_route(api, &call.parts, token, route).await,
    }
}

async fn jobs_route<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    token: Option<String>,
    route: Route,
) -> Result<Response, Stop> {
    match route {
        Route::LatestJob(edition) => {
            let wanted = href(parts)
                .filter(|h| (1..=1024).contains(&wordperch_core::utf16::utf16_len(h)))
                .ok_or(refused("invalid_anchor"))?;
            let latest = on_edition(api, token, edition, move |db, user, e, now| {
                S::StudyJobs::latest(db, user, e, &wanted, now)
            })
            .await?;
            Ok(latest.map_or_else(private_no_content, |job| ok(&job)))
        }
        Route::Job { edition, id } => {
            job_id(&id)?;
            let job = on_edition(api, token, edition, move |db, user, e, now| {
                S::StudyJobs::job(db, user, e, &id, now)
            })
            .await?;
            Ok(ok(&job))
        }
        Route::CancelJob { edition, id } => {
            job_id(&id)?;
            let job = on_edition(api, token, edition, move |db, user, e, now| {
                S::StudyJobs::cancel(db, user, e, &id, now)
            })
            .await?;
            Ok(ok(&job))
        }
        Route::Models
        | Route::Grants
        | Route::ChangeGrant
        | Route::Notes(_)
        | Route::SaveNote(_)
        | Route::History { .. }
        | Route::Revise { .. }
        | Route::Markdown { .. } => Err(super::account::misrouted()),
    }
}

async fn on_edition<S: Services, T: Send + 'static>(
    api: &Arc<Api<S>>,
    token: Option<String>,
    edition: String,
    block: impl FnOnce(&rusqlite::Connection, &str, &str, i64) -> wordperch_store::Result<T> + Send + 'static,
) -> Result<T, Stop> {
    let reader = reader(api, token, false).await?;
    checked_edition(api, &reader, &edition, false).await?;
    in_edition(api, &reader, move |db, user, now| block(db, user, &edition, now)).await
}

fn markdown<S: Services>(note: &notes::Note) -> Response {
    let mut reply = Response::new(Body::from(S::StudyNotes::markdown(note)));
    let headers = reply.headers_mut();
    super::support::private(headers);
    if let Ok(name) = HeaderValue::from_str(&format!("attachment; filename=wordperch-{}.md", note.id)) {
        headers.insert(header::CONTENT_DISPOSITION, name);
    }
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/markdown; charset=utf-8"),
    );
    reply
}

fn sweep<S: Services>(tx: &rusqlite::Transaction<'_>) -> wordperch_store::Result<()> {
    let now = wordperch_store::now();
    S::Study::sweep(tx, now)?;
    S::AiLedger::expire_receipts(tx, now)
}

pub(super) fn spawn_sweep<S: Services>(api: &Arc<Api<S>>) {
    let api = Arc::clone(api);
    tokio::spawn(async move {
        loop {
            let swept = diagnostics::round("study_sweep", api.db(|store| store.write(sweep::<S>))).await;
            if let Err(error) = swept {
                tracing::debug!(%error, "The study and metadata job sweep failed; the next one tries again");
            }
            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        }
    });
}
