//! The server's job queue (Kotlin `jobs/JobRoutes.kt`, M7): the owner's list in Admin → Jobs, starting a backup,
//! pausing, resuming, cancelling and reordering jobs, and a reader's own jobs on their devices; and the `backup`
//! runner, which Kotlin leaves to the front door under its `backup-runs` switch.
//!
//! What a job offers and advises depends on the kinds Kotlin's queue has registered (S14, [`Registered`]): its
//! catalogue and pages kinds exist once it serves a library, which Rust asks Kotlin as its other library routes do.
//! A control only changes the row: a run of either process sees its token gone at its next report and stops.

use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use tokio::sync::Notify;
use wordperch_accounts::{Error, now, reader};
use wordperch_jobs::{Action, Controlled, Registered, Run, ServerJobs, Share, backup};

use super::Api;
use super::account::{Call, Private, Stop, finish, ok, owner, token, trusted, untrusted};
use super::support::error;

/// Wakes the backup runner when a backup is queued or a job resumed, as Kotlin's queue wakes on `submit`.
static WAKE: Notify = Notify::const_new();

/// One job route, by method and path.
#[derive(Debug, Clone)]
pub(super) enum Route {
    Admin,
    Backup,
    Control { id: String, action: String },
    Reader { display: bool },
}

/// `local` is the path after `/api/v2/`.
pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    match (method, local) {
        (&Method::GET, "admin/jobs") => Some(Route::Admin),
        (&Method::POST, "admin/jobs/backup") => Some(Route::Backup),
        (&Method::GET, "jobs") => Some(Route::Reader { display: false }),
        (&Method::GET, "display/jobs") => Some(Route::Reader { display: true }),
        (&Method::POST, local) => {
            let (id, action) = local.strip_prefix("admin/jobs/")?.split_once('/')?;
            Some(Route::Control {
                id: super::segment(id)?,
                action: super::segment(action)?,
            })
        }
        _ => None,
    }
}

/// Answers a job route, or gives the request back for Kotlin. Every refusal comes before the reply is private.
pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let call = Call { parts, body };
    let result = match route {
        Route::Admin => admin(api, &call.parts).await,
        Route::Backup => start_backup(api, &call.parts).await,
        Route::Control { id, action } => control(api, &call.parts, id, action).await,
        Route::Reader { display } => mine(api, &call.parts, display).await,
    };
    finish(call, Private::After, result)
}

/// The kinds Kotlin's queue has now; a Kotlin that can't be asked answers the request itself.
async fn registered(api: &Api) -> Result<Registered, Stop> {
    match api.library_served().await {
        None => Err(Stop::Forward),
        Some(library) => Ok(Registered {
            library,
            catalog_syncs: api.config.catalog_syncs,
        }),
    }
}

/// The owner's list, the reply of every owner route here.
async fn listed(api: &Arc<Api>, registered: Registered) -> Result<Response, Stop> {
    let jobs = api
        .db(move |store| store.read(|db| Ok(wordperch_jobs::list(db, registered, now())?)))
        .await?;
    Ok(ok(&ServerJobs { jobs }))
}

async fn admin(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
    owner(api, parts).await?;
    let registered = registered(api).await?;
    listed(api, registered).await
}

/// Kotlin's `sourceOwner` for a browser: a trusted origin, then the owner's session.
async fn source_owner(api: &Arc<Api>, parts: &Parts) -> Result<(), Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    owner(api, parts).await
}

/// Queues a backup unless one waits, runs or is paused, then lists the jobs.
async fn start_backup(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
    source_owner(api, parts).await?;
    let registered = registered(api).await?;
    let id = wordperch_accounts::uuid()?;
    api.db(move |store| {
        store.write(|tx| {
            Ok(wordperch_jobs::submit(
                tx,
                &id,
                backup::KIND,
                backup::SUBJECT,
                backup::TITLE,
                None,
                now(),
            )?)
        })
    })
    .await?;
    WAKE.notify_one();
    listed(api, registered).await
}

async fn control(api: &Arc<Api>, parts: &Parts, id: String, action: String) -> Result<Response, Stop> {
    source_owner(api, parts).await?;
    let Some(action) = Action::parse(&action) else {
        return Err(Stop::Reply(error(StatusCode::NOT_FOUND, "job_action_unknown")));
    };
    let registered = registered(api).await?;
    let done = api
        .db(move |store| store.write(|tx| Ok(wordperch_jobs::control(tx, &id, action, registered, now())?)))
        .await?;
    if done == Controlled::Unavailable {
        return Err(Stop::Reply(error(StatusCode::CONFLICT, "job_action_unavailable")));
    }
    WAKE.notify_one();
    listed(api, registered).await
}

/// A reader's own jobs and the server's, without names or controls; a paired TV sees its reader's.
async fn mine(api: &Arc<Api>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    let token = token(api, parts, display).await?;
    let registered = registered(api).await?;
    let jobs = api
        .db(move |store| {
            let now = now();
            let grant = reader::signed_in(store, token.as_deref(), display, now)?;
            store.read(|db| Ok(wordperch_jobs::for_reader(db, &grant.id, registered, now)?))
        })
        .await?;
    Ok(ok(&ServerJobs { jobs }))
}

/// Starts the queue's work in this process: the `backup` runner, one at a time as Kotlin's single lane, and the
/// pruning of finished jobs, at start and hourly as Kotlin's queue also does (either may; the delete is the same).
pub(super) fn spawn(api: &Arc<Api>) {
    let api = api.clone();
    tokio::spawn(async move {
        let share = Share {
            kind: backup::KIND,
            prefix: "",
        };
        let mut recovered = false;
        let mut pruned: Option<Instant> = None;
        loop {
            let _ = tokio::time::timeout(Duration::from_secs(1), WAKE.notified()).await;
            if !*api.upstream.ready_signal().borrow() {
                continue;
            }
            if !recovered {
                // Only the backups a dead front door left running: Kotlin's queue no longer touches them.
                recovered = api
                    .db(move |store| store.write(|tx| Ok(wordperch_jobs::recover(tx, share, now())?)))
                    .await
                    .is_ok();
            }
            if pruned.is_none_or(|at| at.elapsed() >= Duration::from_secs(3_600)) {
                let _ = api
                    .db(|store| store.write(|tx| Ok(wordperch_jobs::prune(tx, now())?)))
                    .await;
                pruned = Some(Instant::now());
            }
            let waiting = api.db(move |store| store.read(|db| Ok(wordperch_jobs::waiting(db, share)?)));
            if !waiting.await.unwrap_or(false) {
                continue;
            }
            let Ok(token) = wordperch_crypto::tokens::secret_token() else {
                continue;
            };
            let token = token[..32].to_owned();
            let claimed = api
                .db(move |store| store.write(|tx| Ok(wordperch_jobs::claim(tx, share, &token, now())?)))
                .await;
            if let Ok(Some(run)) = claimed {
                run_backup(&api, run).await;
            }
        }
    });
}

/// One backup run, recorded as Kotlin's queue records it: done, failed with the kind's reason, or put back once
/// superseded (a pause or cancel already cleared its token, so that writes nothing).
async fn run_backup(api: &Arc<Api>, run: Run) {
    let (directory, assets) = (api.config.backups.clone(), api.config.assets.clone());
    let progress_run = run.clone();
    let ended = api
        .db(move |store| {
            // A progress write that fails ends the run as Kotlin's would: an unexpected error.
            let mut broken = false;
            let result = backup::run(store, &directory, &assets, &mut |done, total| {
                let reported = store
                    .write(|tx| Ok::<_, Error>(wordperch_jobs::report(tx, &progress_run, done, Some(total), None)?));
                broken |= reported.is_err();
                reported.unwrap_or(false)
            });
            Ok(match result {
                Ok(_) => Ok(()),
                Err(_) if broken => Err(backup::Ended::Failed("unexpected_error")),
                Err(ended) => Err(ended),
            })
        })
        .await
        .unwrap_or(Err(backup::Ended::Failed("unexpected_error")));
    if let Err(backup::Ended::Failed(reason)) = &ended {
        tracing::warn!(job = %run.id, reason, "A backup failed");
    }
    let written = api
        .db(move |store| {
            store.write(|tx| {
                match ended {
                    Ok(()) => wordperch_jobs::finish(tx, &run, "done", None, now())?,
                    Err(backup::Ended::Failed(reason)) => {
                        wordperch_jobs::finish(tx, &run, "failed", Some(reason), now())?;
                    }
                    Err(backup::Ended::Superseded) => wordperch_jobs::release(tx, &run)?,
                }
                Ok(())
            })
        })
        .await;
    if let Err(error) = written {
        tracing::warn!(%error, "A backup's end could not be recorded");
    }
}
