use std::sync::Arc;
use std::time::{Duration, Instant};
use wordperch_accounts_api::reader::Reader as _;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use tokio::sync::Notify;
use wordperch_core::language::Language;
use wordperch_jobs_api::titles;
use wordperch_jobs_api::{
    Action, Backup as _, Controlled, Queue as _, Registered, Run, ServerJobs, Share, Submission, backup,
};
use wordperch_store::{Error, now};

use super::account::{Call, Private, Stop, finish, ok, sent_from_here, token};
use super::support::{error, language};
use super::{Api, diagnostics};
use crate::Services;

static WAKE: Notify = Notify::const_new();

pub(super) fn wake() {
    WAKE.notify_one();
}

#[derive(Debug, Clone)]
pub(super) enum Route {
    Admin,
    Backup,
    Control { id: String, action: String },
    Reader { display: bool },
}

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

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let call = Call { parts, body };
    let result = match route {
        Route::Admin => admin(api, &call.parts).await,
        Route::Backup => start_backup(api, &call.parts).await,
        Route::Control { id, action } => control(api, &call.parts, id, action).await,
        Route::Reader { display } => mine(api, &call.parts, display).await,
    };
    Ok(finish(Private::After, result))
}

pub(super) async fn registered<S: Services>(api: &Api<S>) -> Registered {
    Registered {
        library: api.serves_books().await,
        catalog_syncs: true,
    }
}

async fn listed<S: Services>(api: &Arc<Api<S>>, registered: Registered, language: Language) -> Result<Response, Stop> {
    let jobs = api
        .db(move |store| store.read(|db| Ok(S::Jobs::list(db, registered, language, now())?)))
        .await?;
    Ok(ok(&ServerJobs { jobs }))
}

async fn admin<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let registered = registered(api).await;
    listed(api, registered, language(parts)).await
}

async fn start_backup<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    sent_from_here(api, parts)?;
    let registered = registered(api).await;
    back_up_by_hand(api).await?;
    listed(api, registered, language(parts)).await
}

pub(super) async fn back_up_by_hand<S: Services>(api: &Arc<Api<S>>) -> wordperch_store::Result<()> {
    let id = wordperch_store::uuid()?;
    api.db(move |store| {
        store.write(|tx| {
            Ok(S::Jobs::submit(
                tx,
                Submission {
                    id: &id,
                    kind: backup::KIND,
                    subject: backup::SUBJECT,
                    title: titles::backup(Language::English),
                    principal: None,
                },
                now(),
            )?)
        })
    })
    .await?;
    WAKE.notify_one();
    Ok(())
}

async fn control<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String, action: String) -> Result<Response, Stop> {
    sent_from_here(api, parts)?;
    let Some(action) = Action::parse(&action) else {
        return Err(Stop::Reply(error(StatusCode::NOT_FOUND, "job_action_unknown")));
    };
    let registered = registered(api).await;
    let done = api
        .db(move |store| store.write(|tx| Ok(S::Jobs::control(tx, &id, action, registered, now())?)))
        .await?;
    if done == Controlled::Unavailable {
        return Err(Stop::Reply(error(StatusCode::CONFLICT, "job_action_unavailable")));
    }
    WAKE.notify_one();
    listed(api, registered, language(parts)).await
}

async fn mine<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    let token = token(api, parts, display).await?;
    let language = language(parts);
    let registered = registered(api).await;
    let jobs = api
        .db(move |store| {
            let now = now();
            let grant = S::AccountsReader::signed_in(store, token.as_deref(), display, now)?;
            store.read(|db| Ok(S::Jobs::for_reader(db, &grant.id, registered, language, now)?))
        })
        .await?;
    Ok(ok(&ServerJobs { jobs }))
}

#[derive(Debug)]
pub(super) struct Queue {
    started: tokio::sync::watch::Sender<bool>,
}

impl Default for Queue {
    fn default() -> Self {
        Self {
            started: tokio::sync::watch::Sender::new(false),
        }
    }
}

impl Queue {
    pub(super) async fn started(&self) {
        let mut started = self.started.subscribe();
        drop(started.wait_for(|done| *done).await);
    }
}

pub(super) async fn recover<S: Services>(api: &Arc<Api<S>>) {
    let recovered = api.db(|store| store.write(|tx| Ok(S::Jobs::recover(tx, now())?))).await;
    match recovered {
        Ok(count) => {
            if count > 0 {
                tracing::info!(count, "Resuming interrupted jobs");
            }
            api.queue.started.send_replace(true);
        }
        Err(error) => tracing::warn!(%error, "Interrupted jobs could not be put back"),
    }
}

pub(super) fn spawn<S: Services>(api: &Arc<Api<S>>) {
    let api = Arc::clone(api);
    tokio::spawn(async move {
        let share = Share {
            kind: backup::KIND,
            prefix: "",
        };
        let mut pruned: Option<Instant> = None;
        loop {
            if !*api.queue.started.borrow() {
                recover(&api).await;
            }
            if pruned.is_none_or(|at| at.elapsed() >= Duration::from_secs(3_600)) {
                drop(api.db(|store| store.write(|tx| Ok(S::Jobs::prune(tx, now())?))).await);
                pruned = Some(Instant::now());
            }
            let started = *api.queue.started.borrow();
            if started && work(&api, share).await == Next::Restart {
                return;
            }
            let _ = tokio::time::timeout(Duration::from_secs(1), WAKE.notified()).await;
        }
    });
}

#[derive(Debug, PartialEq, Eq)]
enum Next {
    Continue,
    Restart,
}

async fn work<S: Services>(api: &Arc<Api<S>>, share: Share<'static>) -> Next {
    if super::backups::run_waiting_restore(api).await {
        return Next::Restart;
    }
    super::backups::queue_nightly(api).await;
    run_waiting_backup(api, share).await;
    Next::Continue
}

async fn run_waiting_backup<S: Services>(api: &Arc<Api<S>>, share: Share<'static>) {
    let waiting = api.db(move |store| store.read(|db| Ok(S::Jobs::waiting(db, share)?)));
    if !waiting.await.unwrap_or(false) {
        return;
    }
    let Ok(token) = wordperch_crypto::tokens::secret_token() else {
        return;
    };
    let token = token[..32].to_owned();
    let claimed = api
        .db(move |store| store.write(|tx| Ok(S::Jobs::claim(tx, share, &token, now())?)))
        .await;
    if let Ok(Some(run)) = claimed {
        run_backup(api, run).await;
    }
}

async fn run_backup<S: Services>(api: &Arc<Api<S>>, run: Run) {
    let (directory, assets) = (api.config.backups.clone(), api.config.assets.clone());
    let progress_run = run.clone();
    let work = api.db(move |store| {
        let mut broken = false;
        let plan = backup::Plan {
            directory: &directory,
            assets: &assets,
            origin: backup::Origin::of_subject(&progress_run.subject),
            keep: None,
        };
        let result = S::Jobs::run(store, plan, &mut |done, total| {
            let reported =
                store.write(|tx| Ok::<_, Error>(S::Jobs::report(tx, &progress_run, done, Some(total), None)?));
            broken |= reported.is_err();
            reported.unwrap_or(false)
        });
        Ok(match result {
            Ok(_) => Ok(()),
            Err(_) if broken => Err(backup::Ended::Failed("unexpected_error")),
            Err(ended) => Err(ended),
        })
    });
    let ended = diagnostics::job(
        "backup",
        async {
            let ended = work.await.unwrap_or(Err(backup::Ended::Failed("unexpected_error")));
            if let Err(backup::Ended::Failed(reason)) = &ended {
                tracing::warn!(job = %run.id, reason, "A backup failed");
            }
            ended
        },
        |ended| match ended {
            backup::Ended::Failed(reason) => Some(*reason),
            backup::Ended::Superseded => Some("superseded"),
        },
    )
    .await;
    let written = api
        .db(move |store| {
            store.write(|tx| {
                match ended {
                    Ok(()) => S::Jobs::finish(tx, &run, "done", None, now())?,
                    Err(backup::Ended::Failed(reason)) => {
                        S::Jobs::finish(tx, &run, "failed", Some(reason), now())?;
                    }
                    Err(backup::Ended::Superseded) => S::Jobs::release(tx, &run)?,
                }
                Ok(())
            })
        })
        .await;
    if let Err(error) = written {
        tracing::warn!(%error, "A backup's end could not be recorded");
    }
    api.alerts.look();
    api.copies.look();
}
