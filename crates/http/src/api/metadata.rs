use std::sync::Arc;
use wordperch_accounts_api::owner::Owner as _;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_study_api::bundle::Bundle as _;
use wordperch_study_api::enrichments::Enrichments as _;
use wordperch_study_api::grants::Grants as _;
use wordperch_study_api::metadata::Metadata as _;

use axum::body::Body;
use axum::extract::Request;
use axum::http::{HeaderValue, Method, header};
use axum::response::Response;
use wordperch_core::reading::shared::is_uuid;
use wordperch_store::Error;
use wordperch_study_api::metadata;
use wordperch_study_api::metadata::Zoned;
use wordperch_study_api::{enrichments, grants};

use super::Api;
use super::account::{Call, Private, Stop, act, early, finish, library, ok, owner, token, trusted, untrusted};
use super::book::{checked_edition, in_edition};
use super::catalog::reader;
use super::edition::permitted;
use crate::Services;

#[derive(Debug, Clone)]
pub(super) enum Route {
    Curators,
    SetCurator(String),
    Fields(String),
    EditField { edition: String, key: String },
    AdminJobs,
    AdminJob { id: String, retry: bool },
    Batches,
    NewBatch,
    Batch(String),
    Job(String),
    ChangeJob { id: String, retry: bool },
    Schedules,
    NewSchedule,
    Schedule(String),
    ChangeSchedule(String),
    DeleteSchedule(String),
    Export,
    Import,
}

fn action(action: &str) -> Option<bool> {
    match action {
        "cancel" => Some(false),
        "retry" => Some(true),
        _ => None,
    }
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    let id = |rest: &str| super::segment(rest);
    Some(match (method, local) {
        (&Method::GET, "admin/curator-grants") => Route::Curators,
        (&Method::PUT, rest) if rest.starts_with("admin/curator-grants/") => {
            Route::SetCurator(id(rest.strip_prefix("admin/curator-grants/")?)?)
        }
        (&Method::GET, "admin/metadata/jobs") => Route::AdminJobs,
        (&Method::POST, rest) if rest.starts_with("admin/metadata/jobs/") => {
            let (job, what) = rest.strip_prefix("admin/metadata/jobs/")?.split_once('/')?;
            Route::AdminJob {
                id: id(job)?,
                retry: action(what)?,
            }
        }
        (&Method::GET, "metadata/batches") => Route::Batches,
        (&Method::GET, "metadata/schedules") => Route::Schedules,
        (&Method::POST, "metadata/batches") => Route::NewBatch,
        (&Method::POST, "metadata/schedules") => Route::NewSchedule,
        (&Method::POST, "metadata/exports") => Route::Export,
        (&Method::POST, "metadata/imports") => Route::Import,
        (&Method::GET, rest) if rest.starts_with("metadata/batches/") => Route::Batch(id(&rest[17..])?),
        (&Method::GET, rest) if rest.starts_with("metadata/jobs/") => Route::Job(id(&rest[14..])?),
        (&Method::POST, rest) if rest.starts_with("metadata/jobs/") => {
            let (job, what) = rest[14..].split_once('/')?;
            Route::ChangeJob {
                id: id(job)?,
                retry: action(what)?,
            }
        }
        (method, rest) if rest.starts_with("metadata/schedules/") => {
            let schedule = id(&rest[19..])?;
            match *method {
                Method::GET => Route::Schedule(schedule),
                Method::PATCH => Route::ChangeSchedule(schedule),
                Method::DELETE => Route::DeleteSchedule(schedule),
                _ => return None,
            }
        }
        (method, rest) => return field_route(method, rest),
    })
}

fn field_route(method: &Method, local: &str) -> Option<Route> {
    let (edition, action) = local.strip_prefix("editions/")?.split_once('/')?;
    let edition = super::segment(edition)?;
    match (method, action) {
        (&Method::GET, "enrichments") => Some(Route::Fields(edition)),
        (&Method::PATCH, "enrichments") => Some(Route::EditField {
            edition,
            key: String::new(),
        }),
        (&Method::PATCH, rest) => {
            let key = rest
                .strip_prefix("enrichments/")?
                .split('/')
                .map(|s| {
                    if s.is_empty() {
                        Some(String::new())
                    } else {
                        super::segment(s)
                    }
                })
                .collect::<Option<Vec<_>>>()?;
            Some(Route::EditField {
                edition,
                key: key.join("/"),
            })
        }
        _ => None,
    }
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let result = match route {
        Route::Export => {
            let result = export(api, &mut call).await;
            return Ok(finish(Private::After, result));
        }
        Route::Curators | Route::SetCurator(_) | Route::AdminJobs | Route::AdminJob { .. } => {
            owner_route(api, &mut call, route).await
        }
        Route::Fields(_) | Route::EditField { .. } | Route::Import => fields_route(api, &mut call, route).await,
        route @ (Route::Batches
        | Route::NewBatch
        | Route::Batch(_)
        | Route::Job(_)
        | Route::ChangeJob { .. }
        | Route::Schedules
        | Route::NewSchedule
        | Route::Schedule(_)
        | Route::ChangeSchedule(_)
        | Route::DeleteSchedule(_)) => reader_route(api, &mut call, route).await,
    };
    Ok(finish(Private::Before, result))
}

fn refused(code: &'static str) -> Stop {
    Stop::Fail(Error::Failure(code))
}

fn checked(id: &str, code: &'static str) -> Result<(), Stop> {
    if is_uuid(id) {
        Ok(())
    } else {
        Err(Stop::Reply(super::support::failure(&Error::Failure(code))))
    }
}

async fn served<S: Services>(api: &Arc<Api<S>>) -> Result<(), Stop> {
    early(library(api).await)
}

async fn reader_route<S: Services>(api: &Arc<Api<S>>, call: &mut Call, route: Route) -> Result<Response, Stop> {
    let change = !matches!(
        route,
        Route::Batches | Route::Batch(_) | Route::Job(_) | Route::Schedules | Route::Schedule(_)
    );
    if change {
        permitted(api, &call.parts, |p| p.metadata).await?;
        if !trusted(api, &call.parts) {
            return Err(untrusted());
        }
    }
    let token = early(token(api, &call.parts, false).await)?;
    match route {
        Route::Batches => Ok(ok(&act(api, token, false, false, |db, g, _| {
            S::StudyMetadata::batches(db, &g.id)
        })
        .await?)),
        Route::Batch(id) => {
            checked(&id, "metadata_batch_not_found")?;
            Ok(ok(&act(api, token, false, false, move |db, g, _| {
                S::StudyMetadata::batch(db, &g.id, &id)
            })
            .await?))
        }
        Route::Job(id) => {
            checked(&id, "metadata_job_not_found")?;
            Ok(ok(&act(api, token, false, false, move |db, g, _| {
                S::StudyMetadata::job(db, &g.id, &id)
            })
            .await?))
        }
        Route::ChangeJob { id, retry } => {
            checked(&id, "metadata_job_not_found")?;
            let job = act(api, token, false, true, move |db, g, now| {
                if retry {
                    S::StudyMetadata::retry(db, &g.id, &id, now)
                } else {
                    S::StudyMetadata::cancel(db, &g.id, &id, now)
                }
            })
            .await?;
            Ok(ok(&job))
        }
        Route::NewBatch => {
            let batch: metadata::NewBatch = call.json(32_768, "invalid_metadata_batch").await?;
            if !is_uuid(&batch.operation_id) {
                return early(Err(refused("invalid_metadata_batch")));
            }
            early(no_provider(api, token, batch.provider_id).await)
        }
        Route::NewSchedule => {
            let schedule: metadata::NewSchedule = call.json(32_768, "invalid_metadata_schedule").await?;
            no_provider(api, token, schedule.provider_id).await
        }
        route @ (Route::Curators
        | Route::SetCurator(_)
        | Route::Fields(_)
        | Route::EditField { .. }
        | Route::AdminJobs
        | Route::AdminJob { .. }
        | Route::Schedules
        | Route::Schedule(_)
        | Route::ChangeSchedule(_)
        | Route::DeleteSchedule(_)
        | Route::Export
        | Route::Import) => schedule_route(api, call, token, route).await,
    }
}

async fn no_provider<S: Services>(
    api: &Arc<Api<S>>,
    token: Option<String>,
    provider: Option<String>,
) -> Result<Response, Stop> {
    api.db(move |store| S::AccountsReader::signed_in(store, token.as_deref(), false, wordperch_store::now()))
        .await?;
    Err(Stop::Fail(S::StudyMetadata::no_provider(provider.as_deref())))
}

fn zoned<T: serde::Serialize>(answer: Zoned<T>) -> Response {
    match answer {
        Zoned::Done(value) => ok(&value),
        Zoned::Unreadable(message) => {
            let mut reply = super::support::internal(&message);
            super::support::private(reply.headers_mut());
            reply
        }
    }
}

async fn schedule_route<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    token: Option<String>,
    route: Route,
) -> Result<Response, Stop> {
    match route {
        Route::Schedules => Ok(zoned(
            act(api, token, false, false, |db, g, _| {
                S::StudyMetadata::schedules(db, &g.id)
            })
            .await?,
        )),
        Route::Schedule(id) => {
            checked(&id, "metadata_schedule_not_found")?;
            Ok(zoned(
                act(api, token, false, false, move |db, g, _| {
                    S::StudyMetadata::schedule(db, &g.id, &id)
                })
                .await?,
            ))
        }
        Route::ChangeSchedule(id) => {
            checked(&id, "metadata_schedule_not_found")?;
            let change: metadata::Update = call.json(2048, "invalid_metadata_schedule").await?;
            Ok(zoned(
                act(api, token, false, true, move |db, g, now| {
                    S::StudyMetadata::update(db, &g.id, &id, &change, now)
                })
                .await?,
            ))
        }
        Route::DeleteSchedule(id) => {
            checked(&id, "metadata_schedule_not_found")?;
            Ok(zoned(
                act(api, token, false, true, move |db, g, _| {
                    S::StudyMetadata::delete(db, &g.id, &id)
                })
                .await?,
            ))
        }
        Route::Curators
        | Route::SetCurator(_)
        | Route::Fields(_)
        | Route::EditField { .. }
        | Route::AdminJobs
        | Route::AdminJob { .. }
        | Route::Batches
        | Route::NewBatch
        | Route::Batch(_)
        | Route::Job(_)
        | Route::ChangeJob { .. }
        | Route::NewSchedule
        | Route::Export
        | Route::Import => Err(super::account::misrouted()),
    }
}

fn settle_job<S: Services>(
    tx: &rusqlite::Transaction<'_>,
    id: &str,
    retry: bool,
) -> wordperch_store::Result<metadata::Job> {
    let now = wordperch_store::now();
    let principal = S::StudyMetadata::job_owner(tx, id)?;
    if retry {
        S::StudyMetadata::retry(tx, &principal, id, now)
    } else {
        S::StudyMetadata::cancel(tx, &principal, id, now)
    }
}

async fn owner_route<S: Services>(api: &Arc<Api<S>>, call: &mut Call, route: Route) -> Result<Response, Stop> {
    let change = matches!(route, Route::SetCurator(_) | Route::AdminJob { .. });
    if change && !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    owner(api, &call.parts).await?;
    let cookie = super::support::cookie(&call.parts.headers, super::keys::OWNER_COOKIE).map(str::to_owned);
    match route {
        Route::AdminJobs => Ok(ok(&api.db(|store| store.read(S::StudyMetadata::admin_jobs)).await?)),
        Route::AdminJob { id, retry } => {
            checked(&id, "metadata_job_not_found")?;
            let job = api
                .db(move |store| store.write(|tx| settle_job::<S>(tx, &id, retry)))
                .await?;
            Ok(ok(&job))
        }
        Route::Curators => {
            served(api).await?;
            Ok(ok(&curators(api, cookie, None).await?))
        }
        Route::SetCurator(id) => {
            served(api).await?;
            checked(&id, "provider_reader_not_found")?;
            let change: grants::CuratorChange = call.json(2048, "invalid_enrichment_edit").await?;
            Ok(ok(&curators(api, cookie, Some((id, change.curator))).await?.pop()))
        }
        Route::Fields(_)
        | Route::EditField { .. }
        | Route::Batches
        | Route::NewBatch
        | Route::Batch(_)
        | Route::Job(_)
        | Route::ChangeJob { .. }
        | Route::Schedules
        | Route::NewSchedule
        | Route::Schedule(_)
        | Route::ChangeSchedule(_)
        | Route::DeleteSchedule(_)
        | Route::Export
        | Route::Import => Err(super::account::misrouted()),
    }
}

async fn curators<S: Services>(
    api: &Arc<Api<S>>,
    cookie: Option<String>,
    change: Option<(String, bool)>,
) -> Result<Vec<grants::Curator>, Stop> {
    Ok(api
        .db(move |store| {
            store.write(|tx| {
                let now = wordperch_store::now();
                if S::AccountsOwner::for_session(tx, cookie.as_deref(), now)?.is_none() {
                    return Err(Error::Failure("owner_required"));
                }
                let source = S::AccountsReader::active_connection(tx)?.ok_or(Error::Failure("source_changed"))?;
                match change {
                    None => S::StudyGrants::curators(tx, &source),
                    Some((id, curator)) => Ok(vec![S::StudyGrants::set_curator(tx, &source, &id, curator, now)?]),
                }
            })
        })
        .await?)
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

async fn fields_route<S: Services>(api: &Arc<Api<S>>, call: &mut Call, route: Route) -> Result<Response, Stop> {
    match route {
        Route::Fields(edition) => {
            let token = early(token(api, &call.parts, false).await)?;
            let shown = on_edition(api, token, edition, |db, user, e, _| {
                S::StudyEnrichments::read::<S::StudyReading>(db, user, e, false)
            })
            .await?;
            Ok(ok(&shown))
        }
        Route::EditField { edition, key } => {
            permitted(api, &call.parts, |p| p.metadata).await?;
            if !trusted(api, &call.parts) {
                return Err(untrusted());
            }
            let token = early(token(api, &call.parts, false).await)?;
            let edit: enrichments::Edit = call.json(16_384, "invalid_enrichment_edit").await?;
            if !is_uuid(&edit.operation_id) {
                return early(Err(refused("invalid_enrichment_edit")));
            }
            let field = on_edition(api, token, edition, move |db, user, e, now| {
                S::StudyEnrichments::edit(db, user, e, &key, &edit, now)
            })
            .await?;
            Ok(ok(&field))
        }
        Route::Curators
        | Route::SetCurator(_)
        | Route::AdminJobs
        | Route::AdminJob { .. }
        | Route::Batches
        | Route::NewBatch
        | Route::Batch(_)
        | Route::Job(_)
        | Route::ChangeJob { .. }
        | Route::Schedules
        | Route::NewSchedule
        | Route::Schedule(_)
        | Route::ChangeSchedule(_)
        | Route::DeleteSchedule(_)
        | Route::Export
        | Route::Import => import(api, call).await,
    }
}

async fn export<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = token(api, &call.parts, false).await?;
    let request: enrichments::Export = call.json(2048, "invalid_enrichment_export").await?;
    let edition = request.edition_id.clone();
    let zip = on_edition(api, token, edition, move |db, user, _, _| {
        S::StudyEnrichments::export::<S::StudyReading>(db, user, &request)
    })
    .await?;
    let mut reply = Response::new(Body::from(zip));
    let headers = reply.headers_mut();
    super::support::private(headers);
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=wordperch-metadata.wordperch.zip"),
    );
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/zip"));
    Ok(reply)
}

const MAX_BUNDLE: usize = 4 * 1024 * 1024;

async fn import<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    permitted(api, &call.parts, |p| p.upload).await?;
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = early(token(api, &call.parts, false).await)?;
    let audience = super::reading::param(&call.parts, "audience").unwrap_or_else(|| "private".into());
    let dry_run = super::reading::param(&call.parts, "dryRun").as_deref() != Some("false");
    let operation = super::support::header(&call.parts.headers, "idempotency-key").filter(|k| is_uuid(k));
    let bundle = match axum::body::to_bytes(std::mem::take(&mut call.body), MAX_BUNDLE + 1).await {
        Ok(bytes) if !bytes.is_empty() && bytes.len() <= MAX_BUNDLE => bytes,
        _ => return early(Err(refused("invalid_enrichment_import"))),
    };
    call.body = Body::from(bundle.clone());
    let imported = act(api, token, false, true, move |db, g, now| {
        S::StudyBundle::import::<S::StudyReading>(
            db,
            &g.id,
            &bundle,
            wordperch_study_api::bundle::Import {
                audience: &audience,
                dry_run,
                operation: operation.as_deref(),
            },
            now,
        )
    })
    .await?;
    Ok(ok(&imported))
}
