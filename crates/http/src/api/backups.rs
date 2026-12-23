use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use serde::Serialize;
use wordperch_accounts_api::owner::Owner as _;
use wordperch_contract::types as t;
use wordperch_jobs_api::backup::{self, Clock, Origin, Plan, Saved};
use wordperch_jobs_api::{Backup as _, Queue as _, ServerJob, Submission};
use wordperch_store::replace::{self, Phase, Restoration, Status};
use wordperch_store::{Error, Store, now};

use super::Api;
use super::account::{Call, Private, Stop, finish, ok, owner, owner_session, trusted, untrusted};
use super::support::{error, private_json};
use crate::Services;

const NIGHTLY_LOOK: Duration = Duration::from_secs(60);

#[derive(Debug, Clone)]
pub(super) enum Route {
    List,
    Effects(String),
    Delete(String),
    Restore(String),
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    if local == "admin/backups" {
        return (*method == Method::GET).then_some(Route::List);
    }
    let rest = local.strip_prefix("admin/backups/")?;
    match (method, rest.strip_suffix("/restore")) {
        (&Method::POST, Some(name)) => super::segment(name).map(Route::Restore),
        (&Method::GET, None) => super::segment(rest).map(Route::Effects),
        (&Method::DELETE, None) => super::segment(rest).map(Route::Delete),
        _ => None,
    }
}

#[derive(Debug, Default)]
pub(super) struct State {
    restoring: Mutex<Option<String>>,
    looked: Mutex<Option<Instant>>,
}

impl State {
    pub(super) fn restoring(&self) -> Option<String> {
        self.restoring.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn begin(&self, state: &Path, name: &str) -> io::Result<bool> {
        let mut restoring = self.restoring.lock().unwrap_or_else(PoisonError::into_inner);
        if restoring.is_some() {
            return Ok(false);
        }
        replace::record(state, &Status::new(name.to_owned(), Phase::Preparing, None))?;
        *restoring = Some(name.to_owned());
        Ok(true)
    }

    fn fail(&self, state: &Path, name: String, reason: &str) -> io::Result<()> {
        let mut restoring = self.restoring.lock().unwrap_or_else(PoisonError::into_inner);
        let written = replace::record(state, &Status::new(name, Phase::Failed, Some(reason)));
        *restoring = None;
        written
    }

    fn time_to_look(&self) -> bool {
        let mut looked = self.looked.lock().unwrap_or_else(PoisonError::into_inner);
        let due = looked.is_none_or(|at| at.elapsed() >= NIGHTLY_LOOK);
        if due {
            *looked = Some(Instant::now());
        }
        due
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Listing {
    backups: Vec<t::SavedBackup>,
    running: Option<ServerJob>,
    failed: Option<ServerJob>,
    nightly: bool,
    restore: Option<t::RestoreStatus>,
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let call = Call { parts, body };
    let result = match route {
        Route::List => list(api, &call.parts).await,
        Route::Effects(name) => effects(api, &call.parts, name).await,
        Route::Delete(name) => delete(api, &call.parts, name).await,
        Route::Restore(name) => restore(api, &call.parts, name).await,
    };
    Ok(finish(Private::After, result))
}

pub(super) async fn signed_in_owner<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<(), Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    owner_session(api, parts).await
}

fn refuse(status: StatusCode, code: &str) -> Stop {
    Stop::Reply(error(status, code))
}

async fn list<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    owner(api, parts).await?;
    let mut found = listed(api).await?;
    if super::script_keys::owner_key(parts)
        && let Some(restore) = &mut found.restore
    {
        restore.passwords = None;
        restore.passkeys = None;
    }
    Ok(ok(&found))
}

async fn listed<S: Services>(api: &Arc<Api<S>>) -> Result<Listing, Stop> {
    let registered = super::jobs::registered(api).await;
    let directory = api.config.backups.clone();
    let state = api.config.state.clone();
    let nightly = api.config.upkeep.nightly_backups;
    Ok(api
        .db(move |store| {
            let jobs = store.read(|db| Ok::<_, Error>(S::Jobs::list(db, registered, now())?))?;
            let saved = S::Jobs::list_saved(&directory);
            let (running, failed) = backup_jobs(jobs, &saved);
            Ok(Listing {
                backups: saved.into_iter().map(shown).collect(),
                running,
                failed,
                nightly,
                restore: replace::status(&state).map(restore_status),
            })
        })
        .await?)
}

fn backup_jobs(jobs: Vec<ServerJob>, saved: &[Saved]) -> (Option<ServerJob>, Option<ServerJob>) {
    let (open, ended): (Vec<_>, Vec<_>) = jobs
        .into_iter()
        .filter(|job| job.kind == backup::KIND)
        .partition(|job| matches!(job.state.as_str(), "queued" | "running" | "paused"));
    let running = open.into_iter().max_by_key(|job| job.state == "running");
    let failed = ended
        .into_iter()
        .filter(|job| job.state != "cancelled")
        .max_by_key(|job| job.finished_at)
        .filter(|job| job.state == "failed")
        .filter(|job| newest(saved).is_none_or(|at| job.finished_at.is_some_and(|ended| ended > at)));
    (running, failed)
}

pub(super) fn newest(saved: &[Saved]) -> Option<i64> {
    saved
        .iter()
        .filter(|found| found.origin != Origin::BeforeRestore)
        .map(|found| found.at)
        .max()
}

fn shown(saved: Saved) -> t::SavedBackup {
    t::SavedBackup {
        name: saved.name,
        origin: match saved.origin {
            Origin::Manual => t::BackupOrigin::Manual,
            Origin::Nightly => t::BackupOrigin::Nightly,
            Origin::BeforeRestore => t::BackupOrigin::BeforeRestore,
        },
        at: saved.at,
        bytes: i64::try_from(saved.bytes).unwrap_or(i64::MAX),
    }
}

async fn effects<S: Services>(api: &Arc<Api<S>>, parts: &Parts, name: String) -> Result<Response, Stop> {
    signed_in_owner(api, parts).await?;
    known(api, &name).await?;
    let backup = api.config.backups.join(name);
    let found = api
        .db(move |store| store.read(|db| Ok(replace::foreseen(db, &backup))))
        .await?
        .inspect_err(|error| tracing::warn!(%error, "A backup's sign-ins could not be compared"))
        .ok();
    let (passwords, passkeys) = found.map_or((None, None), |found| (found.passwords, found.passkeys));
    Ok(ok(&t::BackupEffects { passwords, passkeys }))
}

fn restore_status(status: Status) -> t::RestoreStatus {
    let effects = status.effects.filter(|_| status.phase == Phase::Done);
    t::RestoreStatus {
        backup: status.backup,
        state: match status.phase {
            Phase::Preparing => t::RestoreStatusState::Preparing,
            Phase::Restarting => t::RestoreStatusState::Restarting,
            Phase::Done => t::RestoreStatusState::Done,
            Phase::Failed => t::RestoreStatusState::Failed,
        },
        at: status.at,
        advice: status
            .reason
            .as_deref()
            .map(|reason| backup::restore_advice(reason).to_owned()),
        reason: status.reason,
        access_kept: effects.as_ref().map(|found| found.access_kept),
        passwords: effects.as_ref().and_then(|found| found.passwords.clone()),
        passkeys: effects.and_then(|found| found.passkeys),
    }
}

async fn known<S: Services>(api: &Arc<Api<S>>, name: &str) -> Result<(), Stop> {
    let (directory, name) = (api.config.backups.clone(), name.to_owned());
    let known = api
        .db(move |_| Ok(S::Jobs::list_saved(&directory).iter().any(|saved| saved.name == name)))
        .await?;
    if known {
        Ok(())
    } else {
        Err(refuse(StatusCode::NOT_FOUND, "backup_not_found"))
    }
}

async fn delete<S: Services>(api: &Arc<Api<S>>, parts: &Parts, name: String) -> Result<Response, Stop> {
    signed_in_owner(api, parts).await?;
    if api.backups.restoring().is_some_and(|restoring| restoring == name) {
        return Err(refuse(StatusCode::CONFLICT, "backup_in_use"));
    }
    let directory = api.config.backups.clone();
    let removed = api
        .db(move |_| {
            S::Jobs::remove(&directory, &name)
                .inspect_err(|error| tracing::warn!(%error, "A backup could not be deleted"))
                .map_err(|_| Error::Internal("a backup could not be deleted"))
        })
        .await?;
    if !removed {
        return Err(refuse(StatusCode::NOT_FOUND, "backup_not_found"));
    }
    api.alerts.look();
    Ok(ok(&listed(api).await?))
}

async fn restore<S: Services>(api: &Arc<Api<S>>, parts: &Parts, name: String) -> Result<Response, Stop> {
    signed_in_owner(api, parts).await?;
    known(api, &name).await?;
    let worker = Arc::clone(api);
    let begun = tokio::task::spawn_blocking(move || worker.backups.begin(&worker.config.state, &name)).await;
    match begun {
        Ok(Ok(true)) => {}
        Ok(Ok(false)) => return Err(refuse(StatusCode::CONFLICT, "restore_running")),
        Ok(Err(_)) | Err(_) => return Err(refuse(StatusCode::SERVICE_UNAVAILABLE, "restore_write_failed")),
    }
    super::jobs::wake();
    Ok(private_json(StatusCode::ACCEPTED, &listed(api).await?))
}

pub(super) async fn run_waiting_restore<S: Services>(api: &Arc<Api<S>>) -> bool {
    let Some(name) = api.backups.restoring() else {
        return false;
    };
    tracing::info!(backup = %name, "Restoring a backup");
    let worker = Arc::clone(api);
    let backup = name.clone();
    let prepared = api.db(move |store| Ok(prepare(&worker, store, &backup))).await;
    let reason = match prepared {
        Ok(Ok(())) => {
            tracing::info!(backup = %name, "The backup is ready; restarting to use it");
            api.config.upkeep.restart.ask();
            return true;
        }
        Ok(Err(reason)) => reason,
        Err(_) => backup::RESTORE_BACKUP_FAILED,
    };
    give_up(api, name, reason).await;
    false
}

async fn give_up<S: Services>(api: &Arc<Api<S>>, name: String, reason: &'static str) {
    tracing::warn!(backup = %name, reason, "The backup could not be restored; nothing changed");
    let worker = Arc::clone(api);
    let written = tokio::task::spawn_blocking(move || worker.backups.fail(&worker.config.state, name, reason)).await;
    if !matches!(written, Ok(Ok(()))) {
        tracing::warn!("The restore's failure could not be recorded");
    }
}

fn prepare<S: Services>(api: &Api<S>, store: &Store, name: &str) -> Result<(), &'static str> {
    let config = &api.config;
    let plan = Plan {
        directory: &config.backups,
        assets: &config.assets,
        origin: Origin::BeforeRestore,
        keep: Some(name),
    };
    S::Jobs::run(store, plan, &mut |_, _| true).map_err(|ended| match ended {
        backup::Ended::Failed("backup_no_space") => backup::RESTORE_NO_SPACE,
        backup::Ended::Failed(_) | backup::Ended::Superseded => backup::RESTORE_BACKUP_FAILED,
    })?;
    let restoration = Restoration::new(&config.state, &config.assets);
    restoration.stage(&config.backups.join(name)).map_err(|error| {
        tracing::warn!(%error, "The backup could not be prepared");
        error.reason()
    })?;
    let ready = Status::new(name.to_owned(), Phase::Restarting, None);
    if replace::record(&config.state, &ready).is_err() {
        drop(restoration.discard());
        return Err("restore_write_failed");
    }
    Ok(())
}

pub(super) async fn queue_nightly<S: Services>(api: &Arc<Api<S>>) {
    if !api.config.upkeep.nightly_backups || !api.backups.time_to_look() {
        return;
    }
    let directory = api.config.backups.clone();
    let up = i64::try_from(api.started.elapsed().as_secs()).unwrap_or(i64::MAX);
    let queued = api
        .db(move |store| {
            let now = now();
            let local = now + i64::from(wordperch_core::java::system_offset(now));
            let clock = Clock {
                now,
                hour: local.rem_euclid(86_400) / 3_600,
                up,
            };
            if !S::Jobs::due(&S::Jobs::list_saved(&directory), clock) {
                return Ok(false);
            }
            let id = wordperch_store::uuid()?;
            store.write(|tx| submit_nightly::<S>(tx, &id, now))
        })
        .await;
    if let Err(error) = queued {
        tracing::warn!(%error, "The nightly backup could not be queued");
    }
}

fn submit_nightly<S: Services>(tx: &rusqlite::Transaction<'_>, id: &str, now: i64) -> wordperch_store::Result<bool> {
    let owned = S::AccountsOwner::name(tx)?.is_some();
    let busy = S::Jobs::open_state(tx, backup::KIND, backup::SUBJECT)?.is_some();
    let wanted = S::Jobs::wants(tx, backup::KIND, backup::NIGHTLY_SUBJECT, backup::NIGHTLY_REST, now)?;
    if !owned || busy || !wanted {
        return Ok(false);
    }
    S::Jobs::submit(
        tx,
        Submission {
            id,
            kind: backup::KIND,
            subject: backup::NIGHTLY_SUBJECT,
            title: backup::NIGHTLY_TITLE,
            principal: None,
        },
        now,
    )?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BACKUP: &str = "wordperch-20261221-030000-nightly";

    fn phase(state: &Path) -> Option<Phase> {
        replace::status(state).map(|found| found.phase)
    }

    fn wait_until(reached: impl Fn() -> bool) {
        while !reached() {
            std::thread::yield_now();
        }
    }

    fn try_again_as_it_fails(state: &Path, backups: &State) {
        assert!(backups.begin(state, BACKUP).unwrap());
        std::thread::scope(|scope| {
            scope.spawn(|| backups.fail(state, BACKUP.to_owned(), "backup_damaged").unwrap());
            wait_until(|| phase(state) == Some(Phase::Failed));
            assert!(backups.begin(state, BACKUP).unwrap(), "it was refused");
        });
        assert_eq!(phase(state), Some(Phase::Preparing), "the old end replaced it");
        backups.fail(state, BACKUP.to_owned(), "backup_damaged").unwrap();
    }

    fn fail_as_it_starts(state: &Path, backups: &State) {
        std::thread::scope(|scope| {
            scope.spawn(|| assert!(backups.begin(state, BACKUP).unwrap()));
            wait_until(|| backups.restoring().is_some());
            assert_eq!(phase(state), Some(Phase::Preparing));
            backups.fail(state, BACKUP.to_owned(), "backup_damaged").unwrap();
        });
        assert_eq!(phase(state), Some(Phase::Failed), "the start replaced the end");
    }

    #[test]
    fn a_restore_that_says_it_failed_can_be_tried_again_at_once() {
        let folder = tempfile::tempdir().unwrap();
        let backups = State::default();
        for _ in 0..200 {
            try_again_as_it_fails(folder.path(), &backups);
        }
    }

    #[test]
    fn a_waiting_restore_already_says_it_is_preparing() {
        let folder = tempfile::tempdir().unwrap();
        for _ in 0..200 {
            let state = tempfile::tempdir_in(folder.path()).unwrap();
            fail_as_it_starts(state.path(), &State::default());
        }
    }

    #[test]
    fn only_one_restore_runs_at_a_time() {
        let folder = tempfile::tempdir().unwrap();
        let backups = State::default();
        assert!(backups.begin(folder.path(), BACKUP).unwrap());
        assert!(!backups.begin(folder.path(), "another").unwrap());
        assert_eq!(backups.restoring().as_deref(), Some(BACKUP));
        assert_eq!(replace::status(folder.path()).unwrap().backup, BACKUP);
    }

    #[test]
    fn a_start_that_could_not_be_written_leaves_restoring_free() {
        let folder = tempfile::tempdir().unwrap();
        let missing = folder.path().join("missing");
        let backups = State::default();
        assert!(backups.begin(&missing, BACKUP).is_err());
        assert_eq!(backups.restoring(), None);
        assert!(backups.begin(folder.path(), BACKUP).unwrap());
    }
}
