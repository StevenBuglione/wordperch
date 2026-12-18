//! Metadata routes (Kotlin `metadata/MetadataRoutes.kt`): a reader's metadata batches, jobs and schedules, the
//! fields readers add to an edition and their bundles, and the owner's view of every job and of who curates.
//!
//! Making a batch or a schedule needs a reading provider. Kotlin's registry has none while the front door runs
//! plugins, so Rust answers its refusal; with Kotlin's plugins the request stays in Kotlin, as does a bundle only
//! Kotlin's ZIP reader reads as it does. A schedule's zone may be a region's, from the system's time-zone database.
//! Changes under `/metadata` and to an edition's fields need the Metadata permission first, and an import the Upload
//! permission.

use std::sync::Arc;

use axum::body::Body;
use axum::extract::Request;
use axum::http::{HeaderValue, Method, header};
use axum::response::Response;
use wordperch_accounts::Error;
use wordperch_study::metadata::{self, Zoned};
use wordperch_study::{enrichments, grants, is_uuid};

use super::Api;
use super::account::{Call, Private, Stop, act, early, finish, library, ok, owner, token, trusted, untrusted};
use super::book::{checked_edition, in_edition};
use super::catalog::reader;
use super::edition::permitted;

/// One metadata route, by method and path.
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

/// `cancel` or `retry`.
fn action(action: &str) -> Option<bool> {
    match action {
        "cancel" => Some(false),
        "retry" => Some(true),
        _ => None,
    }
}

/// `local` is the path after `/api/v2/`.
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

/// `editions/{edition}/enrichments`, and `PATCH …/enrichments/{field...}` with the field's key in one or more
/// segments.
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
                .map(super::segment)
                .collect::<Option<Vec<_>>>()?;
            Some(Route::EditField {
                edition,
                key: key.join("/"),
            })
        }
        _ => None,
    }
}

/// Answers a metadata route, or gives the request back for Kotlin.
pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
    if matches!(route, Route::NewBatch | Route::NewSchedule) && kotlin_providers(api) {
        return Err(request);
    }
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let result = match route {
        Route::Export => {
            let result = export(api, &mut call).await;
            return finish(call, Private::After, result);
        }
        Route::Curators | Route::SetCurator(_) | Route::AdminJobs | Route::AdminJob { .. } => {
            owner_route(api, &mut call, route).await
        }
        Route::Fields(_) | Route::EditField { .. } | Route::Import => fields_route(api, &mut call, route).await,
        route => reader_route(api, &mut call, route).await,
    };
    finish(call, Private::Before, result)
}

/// Whether Kotlin's registry may hold a reading provider: the plugins it runs when the front door doesn't.
fn kotlin_providers(api: &Api) -> bool {
    !api.config.runs_plugins()
}

fn refused(code: &'static str) -> Stop {
    Stop::Fail(Error::Failure(code))
}

/// An ID in the path: a UUID, else `code`, refused before the reply is private.
fn checked(id: &str, code: &'static str) -> Result<(), Stop> {
    if is_uuid(id) {
        Ok(())
    } else {
        Err(Stop::Reply(super::support::failure(&Error::Failure(code))))
    }
}

/// The library is served, refused before the reply is private.
async fn served(api: &Arc<Api>) -> Result<(), Stop> {
    early(library(api).await)
}

/// The routes under `/metadata`: a change needs the Metadata permission and an Origin; then the library, the ID, and
/// the reader once the reply is private.
async fn reader_route(api: &Arc<Api>, call: &mut Call, route: Route) -> Result<Response, Stop> {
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
            metadata::batches(db, &g.id)
        })
        .await?)),
        Route::Batch(id) => {
            checked(&id, "metadata_batch_not_found")?;
            Ok(ok(&act(api, token, false, false, move |db, g, _| {
                metadata::batch(db, &g.id, &id)
            })
            .await?))
        }
        Route::Job(id) => {
            checked(&id, "metadata_job_not_found")?;
            Ok(ok(&act(api, token, false, false, move |db, g, _| {
                metadata::job(db, &g.id, &id)
            })
            .await?))
        }
        Route::ChangeJob { id, retry } => {
            checked(&id, "metadata_job_not_found")?;
            let job = act(api, token, false, true, move |db, g, now| {
                if retry {
                    metadata::retry(db, &g.id, &id, now)
                } else {
                    metadata::cancel(db, &g.id, &id, now)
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
            // Kotlin makes a schedule's reply private before it asks the registry, unlike a batch's.
            let schedule: metadata::NewSchedule = call.json(32_768, "invalid_metadata_schedule").await?;
            no_provider(api, token, schedule.provider_id).await
        }
        route => schedule_route(api, call, token, route).await,
    }
}

/// `createMetadataBatchForReader` and `createMetadataScheduleForReader` with no reading provider: the reader (their
/// session renewed when it's due), then the registry's refusal. No book is checked and nothing is written or queued.
async fn no_provider(api: &Arc<Api>, token: Option<String>, provider: Option<String>) -> Result<Response, Stop> {
    api.db(move |store| {
        wordperch_accounts::reader::signed_in(store, token.as_deref(), false, wordperch_accounts::now())
    })
    .await?;
    Err(Stop::Fail(metadata::no_provider(provider.as_deref())))
}

/// A schedule's answer, or Kotlin's to the exception a zone `ZoneId.of` refuses throws after the route made its reply
/// private: 500 with the message.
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

async fn schedule_route(
    api: &Arc<Api>,
    call: &mut Call,
    token: Option<String>,
    route: Route,
) -> Result<Response, Stop> {
    match route {
        Route::Schedules => Ok(zoned(
            act(api, token, false, false, |db, g, _| metadata::schedules(db, &g.id)).await?,
        )),
        Route::Schedule(id) => {
            checked(&id, "metadata_schedule_not_found")?;
            Ok(zoned(
                act(api, token, false, false, move |db, g, _| {
                    metadata::schedule(db, &g.id, &id)
                })
                .await?,
            ))
        }
        Route::ChangeSchedule(id) => {
            checked(&id, "metadata_schedule_not_found")?;
            let change: metadata::Update = call.json(2048, "invalid_metadata_schedule").await?;
            Ok(zoned(
                act(api, token, false, true, move |db, g, now| {
                    metadata::update(db, &g.id, &id, &change, now)
                })
                .await?,
            ))
        }
        Route::DeleteSchedule(id) => {
            checked(&id, "metadata_schedule_not_found")?;
            Ok(zoned(
                act(api, token, false, true, move |db, g, _| {
                    metadata::delete(db, &g.id, &id)
                })
                .await?,
            ))
        }
        _ => Err(Stop::Forward),
    }
}

/// The owner's routes: who curates, and every reader's jobs.
async fn owner_route(api: &Arc<Api>, call: &mut Call, route: Route) -> Result<Response, Stop> {
    let change = matches!(route, Route::SetCurator(_) | Route::AdminJob { .. });
    if change && !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    owner(api, &call.parts).await?;
    let cookie = super::support::cookie(&call.parts.headers, super::keys::OWNER_COOKIE).map(str::to_owned);
    match route {
        Route::AdminJobs => Ok(ok(&api.db(|store| store.read(metadata::admin_jobs)).await?)),
        Route::AdminJob { id, retry } => {
            checked(&id, "metadata_job_not_found")?;
            let job = api
                .db(move |store| {
                    store.write(|tx| {
                        let now = wordperch_accounts::now();
                        let principal = metadata::job_owner(tx, &id)?;
                        if retry {
                            metadata::retry(tx, &principal, &id, now)
                        } else {
                            metadata::cancel(tx, &principal, &id, now)
                        }
                    })
                })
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
        _ => Err(Stop::Forward),
    }
}

/// `manageCuratorGrants`: the owner again and the active library, in one transaction, then the list or one change.
async fn curators(
    api: &Arc<Api>,
    cookie: Option<String>,
    change: Option<(String, bool)>,
) -> Result<Vec<grants::Curator>, Stop> {
    Ok(api
        .db(move |store| {
            store.write(|tx| {
                let now = wordperch_accounts::now();
                if wordperch_accounts::owner::for_session(tx, cookie.as_deref(), now)?.is_none() {
                    return Err(Error::Failure("owner_required"));
                }
                let source =
                    wordperch_accounts::reader::active_connection(tx)?.ok_or(Error::Failure("source_changed"))?;
                match change {
                    None => grants::curators(tx, &source),
                    Some((id, curator)) => Ok(vec![grants::set_curator(tx, &source, &id, curator, now)?]),
                }
            })
        })
        .await?)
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

/// An edition's fields, a reader's edit of one, and importing a bundle.
async fn fields_route(api: &Arc<Api>, call: &mut Call, route: Route) -> Result<Response, Stop> {
    match route {
        Route::Fields(edition) => {
            let token = early(token(api, &call.parts, false).await)?;
            let shown = on_edition(api, token, edition, |db, user, e, _| {
                enrichments::read(db, user, e, false)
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
                enrichments::edit(db, user, e, &key, &edit, now)
            })
            .await?;
            Ok(ok(&field))
        }
        _ => import(api, call).await,
    }
}

/// `POST /metadata/exports`: a bundle of the edition's fields, private once it is made.
async fn export(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = token(api, &call.parts, false).await?;
    let request: enrichments::Export = call.json(2048, "invalid_enrichment_export").await?;
    let edition = request.edition_id.clone();
    let zip = on_edition(api, token, edition, move |db, user, _, _| {
        enrichments::export(db, user, &request)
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

/// The most an import's bundle may be.
const MAX_BUNDLE: usize = 4 * 1024 * 1024;

/// `POST /metadata/imports?audience=&dryRun=`: a bundle, its operation in `Idempotency-Key`. A dry run unless
/// `dryRun=false`.
async fn import(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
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
        enrichments::import(db, &g.id, &bundle, &audience, dry_run, operation.as_deref(), now)
    })
    .await?;
    match imported {
        enrichments::Imported::Done(summary) => Ok(ok(&summary)),
        enrichments::Imported::Forward => Err(Stop::Forward),
    }
}
