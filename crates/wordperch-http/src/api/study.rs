//! Study routes (Kotlin `study/StudyRoutes.kt`): a reader's saved study questions and their reflections, the study
//! jobs a local model once worked through, and the owner's view of local models and who may use them.
//!
//! Local models are retired (#271, M10 S5h): making a question (`study-prompt`) and queueing a job are gone from the
//! contract and both servers. Jobs and grants already stored still read; the owner's model list is empty and granting
//! is refused, as with no model configured, so frozen Admin builds still work. Every route under
//! `editions/{edition}/study-…` needs the Intelligence permission first.

use std::sync::Arc;

use axum::body::Body;
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, header};
use axum::response::Response;
use serde::Deserialize;
use wordperch_accounts::Error;
use wordperch_study::{is_uuid, jobs, notes};

use super::Api;
use super::account::{Call, Private, Stop, finish, library, ok, owner, token, trusted, untrusted};
use super::book::{checked_edition, in_edition};
use super::catalog::reader;
use super::edition::permitted;
use super::reading::{href, private_no_content};

/// One study route, by method and path.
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

/// `local` is the path after `/api/v2/`.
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

/// Answers a study route, or gives the request back for Kotlin.
pub(super) async fn serve(
    api: &Arc<Api>,
    request: axum::extract::Request,
    route: Route,
) -> Result<Response, axum::extract::Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let (private, result) = match route {
        Route::Models => (Private::After, models(api, &call.parts).await),
        Route::Grants => (Private::Before, grants(api, &call.parts).await),
        Route::ChangeGrant => (Private::After, change_grant(api, &call.parts).await),
        route => (Private::After, edition_route(api, &mut call, route).await),
    };
    finish(call, private, result)
}

/// `GET /admin/intelligence`: the local models, always none (#271). Kotlin reads the owner cookie itself here, so the
/// owner's key, though `ApiRoutes` lets it through, is refused `owner_required`.
async fn models(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
    super::account::owner_session(api, parts).await?;
    Ok(ok(&[(); 0]))
}

/// The `model` query parameter, which names a local model that isn't there when given.
fn model(parts: &Parts) -> Option<String> {
    super::reading::param(parts, "model")
}

/// `GET /admin/local-provider/grants`: with no local model, nobody may use one. A model named is unknown, refused
/// once the reply is private.
async fn grants(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
    owner(api, parts).await?;
    super::account::early(library(api).await)?;
    match model(parts) {
        Some(_) => Err(Stop::Fail(Error::Failure("provider_not_found"))),
        None => Ok(ok(&[(); 0])),
    }
}

/// `PUT /admin/local-provider/grants/{id}`: with no local model there is nothing to grant.
async fn change_grant(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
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

/// `StudyNoteInput`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SaveBody {
    job_id: String,
}

fn refused(code: &'static str) -> Stop {
    Stop::Fail(Error::Failure(code))
}

/// `studyNoteId()`.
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

/// The routes on one edition: the Intelligence permission, an Origin for a change, the library, the route's own
/// checks, then the reader and their book. Each reply is made private only once it is known.
async fn edition_route(api: &Arc<Api>, call: &mut Call, route: Route) -> Result<Response, Stop> {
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
            let found = on_edition(api, token, edition, |db, user, e, _| notes::list(db, user, e)).await?;
            Ok(ok(&found))
        }
        Route::SaveNote(edition) => {
            let body: SaveBody = call.json(2048, "invalid_reading_batch").await?;
            if !is_uuid(&body.job_id) {
                return Err(refused("invalid_reading_batch"));
            }
            let note = on_edition(api, token, edition, move |db, user, e, now| {
                notes::save(db, user, e, &body.job_id, now)
            })
            .await?;
            Ok(ok(&note))
        }
        Route::History { edition, note } => {
            note_id(&note)?;
            let history = on_edition(api, token, edition, move |db, user, e, _| {
                notes::history(db, user, e, &note)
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
                notes::change(db, user, e, &note, &change, now)
            })
            .await?;
            Ok(ok(&changed))
        }
        Route::Markdown { edition, note } => {
            note_id(&note)?;
            let found = on_edition(api, token, edition, move |db, user, e, _| {
                notes::read(db, user, e, &note)
            })
            .await?;
            Ok(markdown(&found))
        }
        route => jobs_route(api, &call.parts, token, route).await,
    }
}

/// The study jobs of one edition: the latest for a section (204 with none), one job, or cancelling one.
async fn jobs_route(api: &Arc<Api>, parts: &Parts, token: Option<String>, route: Route) -> Result<Response, Stop> {
    match route {
        Route::LatestJob(edition) => {
            let wanted = href(parts)
                .filter(|h| (1..=1024).contains(&wordperch_domain::kotlin::utf16_len(h)))
                .ok_or(refused("invalid_anchor"))?;
            let latest = on_edition(api, token, edition, move |db, user, e, now| {
                jobs::latest(db, user, e, &wanted, now)
            })
            .await?;
            Ok(latest.map_or_else(private_no_content, |job| ok(&job)))
        }
        Route::Job { edition, id } => {
            job_id(&id)?;
            let job = on_edition(api, token, edition, move |db, user, e, now| {
                jobs::job(db, user, e, &id, now)
            })
            .await?;
            Ok(ok(&job))
        }
        Route::CancelJob { edition, id } => {
            job_id(&id)?;
            let job = on_edition(api, token, edition, move |db, user, e, now| {
                jobs::cancel(db, user, e, &id, now)
            })
            .await?;
            Ok(ok(&job))
        }
        _ => Err(Stop::Forward),
    }
}

/// Kotlin's `withEdition(token, edition) { db, user -> … }`.
async fn on_edition<T: Send + 'static>(
    api: &Arc<Api>,
    token: Option<String>,
    edition: String,
    block: impl FnOnce(&rusqlite::Connection, &str, &str, i64) -> wordperch_accounts::Result<T> + Send + 'static,
) -> Result<T, Stop> {
    let reader = reader(api, token, false).await?;
    checked_edition(api, &reader, &edition, false).await?;
    in_edition(api, &reader, move |db, user, now| block(db, user, &edition, now)).await
}

/// The note as a Markdown download: private, then named, as Kotlin sets the headers.
fn markdown(note: &notes::Note) -> Response {
    let mut reply = Response::new(Body::from(notes::markdown(note)));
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

/// The minute sweep (Kotlin's `expireStudyJobs`, `expireMetadataJobs` and `Intelligence.expireReceipts`, in one
/// transaction), as Kotlin runs it beside this one: once Kotlin has the database ready, then every minute. Each step
/// is idempotent, so the two processes sweeping changes nothing.
pub(super) fn spawn_sweep(api: &Arc<Api>) {
    let api = api.clone();
    tokio::spawn(async move {
        let mut ready = api.upstream.ready_signal();
        loop {
            if *ready.borrow_and_update() {
                let swept = api
                    .db(|store| {
                        store.write(|tx| {
                            let now = wordperch_accounts::now();
                            wordperch_study::sweep(tx, now)?;
                            wordperch_intelligence::gate::expire_receipts(tx, now)
                        })
                    })
                    .await;
                if let Err(error) = swept {
                    tracing::debug!(%error, "The study and metadata job sweep failed; the next one tries again");
                }
                tokio::time::sleep(std::time::Duration::from_secs(60)).await;
            } else if ready.changed().await.is_err() {
                return;
            }
        }
    });
}
