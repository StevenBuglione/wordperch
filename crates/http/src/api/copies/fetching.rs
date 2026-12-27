use std::path::Path;
use std::sync::Arc;

use axum::http::StatusCode;
use axum::response::Response;
use wordperch_backup_storage_api::{Copier as _, Fetched, Problem, Storage, Watch};
use wordperch_contract::types as t;
use wordperch_crypto::copies::RecoveryKey;
use wordperch_crypto::tink::Keyset;
use wordperch_jobs_api::Backup as _;

use super::super::account::{Call, Stop, sent_from_here};
use super::super::backups::{listed, refuse};
use super::super::support::{language, private_json};
use super::super::{Api, diagnostics};
use super::{Fetching, MOST, Moved, State, held, looked_in, typed};
use crate::Services;

struct Fetches<'a>(&'a State);

impl Watch for Fetches<'_> {
    fn moved(&self, done: u64, total: u64) {
        *held(&self.0.fetching) = Some(Fetching::Running(Moved { done, total }));
    }
}

impl State {
    fn begin_fetching(&self) -> bool {
        let mut fetching = held(&self.fetching);
        if matches!(*fetching, Some(Fetching::Running(_))) {
            return false;
        }
        *fetching = Some(Fetching::Running(Moved::default()));
        true
    }

    fn end_fetching(&self, problem: Option<Problem>) {
        let mut fetching = held(&self.fetching);
        let moved = match *fetching {
            Some(Fetching::Running(moved) | Fetching::Failed(moved, _)) => moved,
            None => Moved::default(),
        };
        *fetching = problem.map(|problem| Fetching::Failed(moved, problem));
    }
}

pub(super) async fn restore<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let chosen: t::BackupCopyRestore = call.json(MOST, "invalid_backup_storage").await?;
    let key = typed(&chosen.recovery_key)?;
    let storage = looked_in(api, chosen.storage).await?;
    if api.backups.restoring().is_some() || !api.copies.begin_fetching() {
        return Err(refuse(StatusCode::CONFLICT, "restore_running"));
    }
    let worker = Arc::clone(api);
    tokio::spawn(async move {
        let work = async {
            brought_in(&worker, &*storage, &key, &chosen.copy)
                .await
                .inspect_err(|problem| {
                    tracing::warn!(reason = problem.name(), "A copy could not be restored; nothing changed");
                })
        };
        let ended = diagnostics::job("backup_fetch", work, |problem| Some(problem.name())).await;
        worker.copies.end_fetching(ended.err());
        super::super::jobs::wake();
    });
    Ok(private_json(
        StatusCode::ACCEPTED,
        &listed(api, language(&call.parts)).await?,
    ))
}

async fn brought_in<S: Services>(
    api: &Arc<Api<S>>,
    storage: &dyn Storage,
    key: &RecoveryKey,
    copy: &str,
) -> Result<(), Problem> {
    tracing::info!("Fetching a backup copy from the storage");
    let watch = Fetches(&api.copies);
    let fetched = S::BackupStorage::fetch(storage, key, copy, &api.config.backups, &watch).await?;
    let worker = Arc::clone(api);
    tokio::task::spawn_blocking(move || taken_over(&worker, &fetched))
        .await
        .unwrap_or(Err(Problem::NotWritten))
}

fn taken_over<S: Services>(api: &Api<S>, fetched: &Fetched) -> Result<(), Problem> {
    let added = api
        .config
        .key_file
        .as_deref()
        .ok_or(Problem::KeyNotAdded)
        .and_then(|path| add_key(path, &fetched.keyset));
    let begun = added.and_then(|()| {
        let name =
            S::Jobs::adopt(&api.config.backups, &fetched.folder, fetched.made_at).map_err(|_| Problem::NotWritten)?;
        match api.backups.begin(&api.config.state, &name) {
            Ok(true) => Ok(()),
            Ok(false) | Err(_) => Err(Problem::NotWritten),
        }
    });
    if begun.is_err() && fetched.folder.exists() {
        drop(std::fs::remove_dir_all(&fetched.folder));
    }
    begun
}

fn add_key(path: &Path, older: &Keyset) -> Result<(), Problem> {
    let refused = |error: wordperch_crypto::Error| {
        tracing::warn!(%error, "The old server's encryption key could not be added to this one's");
        Problem::KeyNotAdded
    };
    let own = Keyset::read(path).map_err(refused)?;
    let both = own.also_opening(older).map_err(refused)?;
    if both.to_bytes() == own.to_bytes() {
        return Ok(());
    }
    both.replace(path).map_err(refused)
}
