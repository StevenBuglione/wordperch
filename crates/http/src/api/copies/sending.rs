use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::watch;
use wordperch_backup_storage_api::{Choices as _, Copier as _, Job, Last, Opened, Problem, Ready, Sent, Status};
use wordperch_contract::types::MarketplaceState;
use wordperch_core::language::Language;
use wordperch_crypto::tink::Keyset;
use wordperch_jobs_api::Backup as _;
use wordperch_jobs_api::backup::{Origin, Saved};
use wordperch_plugins_api::host::S3_STORAGE;
use wordperch_store::now;

use super::super::{Api, diagnostics};
use super::{Sends, need};
use crate::Services;

const EVERY: Duration = Duration::from_mins(1);
const AGAIN: i64 = 3_600;
const AFTER_A_STOP: i64 = 300;

pub(in crate::api) fn spawn<S: Services>(api: &Arc<Api<S>>) {
    let api = Arc::clone(api);
    tokio::spawn(async move {
        api.queue.started().await;
        let folder = api.config.backups.clone();
        drop(tokio::task::spawn_blocking(move || S::BackupStorage::clear(&folder)).await);
        loop {
            if api.backups.restoring().is_none()
                && let Err(error) = round(&api).await
            {
                tracing::warn!(%error, "The backups could not be looked over for copying");
            }
            drop(tokio::time::timeout(EVERY, api.copies.asked.notified()).await);
        }
    });
}

fn due(status: &Status, newest: &Saved, now: i64) -> bool {
    let sent = status
        .last
        .as_ref()
        .is_some_and(|last| last.made_at > newest.at || last.name == newest.name);
    let wait = if status.trouble.is_some() { AGAIN } else { AFTER_A_STOP };
    let rested = status
        .tried_at
        .is_none_or(|tried| newest.at >= tried || now < tried || now - tried >= wait);
    status.on && !sent && rested
}

pub(super) fn newest<S: Services>(directory: &Path) -> Option<Saved> {
    let saved = S::Jobs::list_saved(directory);
    saved.into_iter().find(|saved| saved.origin != Origin::BeforeRestore)
}

struct Task {
    opened: Box<Opened>,
    newest: Saved,
    last: Option<Last>,
}

async fn wanted<S: Services>(api: &Arc<Api<S>>) -> wordperch_store::Result<Option<Result<Task, Problem>>> {
    let (directory, keys) = (api.config.backups.clone(), api.installation_key());
    api.db(move |store| {
        let status = store.read(S::BackupStorage::status)?;
        let Some(status) = status.filter(|status| status.on) else {
            return Ok(None);
        };
        let Some(newest) = newest::<S>(&directory).filter(|newest| due(&status, newest, now())) else {
            return Ok(None);
        };
        let ready = match keys {
            Some(keys) => store.read(|db| S::BackupStorage::open(db, &keys))?,
            None => Ready::Locked,
        };
        match ready {
            Ready::Off => Ok(None),
            Ready::On(opened) => Ok(Some(Ok(Task {
                opened,
                newest,
                last: status.last,
            }))),
            Ready::Locked => Ok(Some(Err(Problem::Locked))),
        }
    })
    .await
}

async fn recorded<T>(work: impl Future<Output = Result<T, Problem>>) -> Result<T, Problem> {
    let work = async {
        work.await
            .inspect_err(|problem| tracing::warn!(reason = problem.name(), "A backup could not be copied"))
    };
    diagnostics::job("backup_copy", work, |problem| Some(problem.name())).await
}

async fn failed<S: Services>(api: &Arc<Api<S>>, problem: Problem) -> wordperch_store::Result<()> {
    api.db(move |store| store.write(|tx| S::BackupStorage::failed(tx, problem, now())))
        .await?;
    api.alerts.look();
    Ok(())
}

async fn switched_off<S: Services>(api: &Arc<Api<S>>) -> bool {
    let need = need(api, S3_STORAGE, Language::English).await;
    need.is_some_and(|need| matches!(need.state, MarketplaceState::Get | MarketplaceState::Off))
}

async fn round<S: Services>(api: &Arc<Api<S>>) -> wordperch_store::Result<()> {
    let mut settings = api.copies.settings.subscribe();
    let version = *settings.borrow_and_update();
    let Some(wanted) = wanted(api).await? else {
        return Ok(());
    };
    if switched_off(api).await {
        return Ok(());
    }
    let task = match wanted {
        Ok(task) => task,
        Err(problem) => {
            return match recorded(std::future::ready(Err(problem))).await {
                Ok(()) => Ok(()),
                Err(problem) => failed(api, problem).await,
            };
        }
    };
    let set = task.opened.set.id.clone();
    let begun = api
        .db(move |store| store.write(|tx| S::BackupStorage::begin(tx, &set, now())))
        .await?;
    let Some(number) = begun else {
        return Ok(());
    };
    let ended = tokio::select! {
        ended = recorded(send(api, &task, number)) => ended,
        _ = settings.changed() => {
            tracing::info!("Copying a backup stopped, because its storage changed");
            return Ok(());
        }
    };
    match ended {
        Ok(finished) => kept(api, &task.opened, finished, version, settings).await?,
        Err(problem) => return failed(api, problem).await,
    }
    api.alerts.look();
    Ok(())
}

async fn send<S: Services>(api: &Arc<Api<S>>, task: &Task, number: i64) -> Result<Sent, Problem> {
    let progress = Sends(&api.copies);
    let path = api.config.key_file.clone().ok_or(Problem::Locked)?;
    let keyset = tokio::task::spawn_blocking(move || Keyset::read(&path)).await;
    let keyset = keyset.ok().and_then(Result::ok).ok_or(Problem::Locked)?;
    let storage = super::storage(api, &task.opened.place).await?;
    let job = Job {
        set: &task.opened.set,
        backup: &api.config.backups.join(&task.newest.name),
        name: &task.newest.name,
        made_at: task.newest.at,
        number,
        last: task.last.as_ref(),
        keyset: &keyset,
        watch: &progress,
    };
    S::BackupStorage::send(&*storage, job).await
}

async fn kept<S: Services>(
    api: &Arc<Api<S>>,
    opened: &Opened,
    finished: Sent,
    version: u64,
    mut settings: watch::Receiver<u64>,
) -> wordperch_store::Result<()> {
    let (worker, set, copy) = (Arc::clone(api), opened.set.id.clone(), finished.clone());
    let current = api
        .db(move |store| {
            store.write(|tx| {
                let same = *worker.copies.settings.borrow() == version;
                Ok(same && S::BackupStorage::sent(tx, &set, &copy)?)
            })
        })
        .await?;
    if !current {
        return Ok(());
    }
    tracing::info!(
        number = finished.last.number,
        "A copy of the backup was sent and checked"
    );
    let Ok(storage) = super::storage(api, &opened.place).await else {
        return Ok(());
    };
    let tidied = tokio::select! {
        tidied = S::BackupStorage::tidy(&*storage, &opened.set, &opened.former, &finished) => tidied,
        _ = settings.changed() => return Ok(()),
    };
    match tidied {
        Ok(emptied) => {
            api.db(move |store| {
                store.write(|tx| {
                    emptied
                        .iter()
                        .try_for_each(|former| S::BackupStorage::emptied(tx, former))
                })
            })
            .await?;
        }
        Err(problem) => tracing::warn!(reason = problem.name(), "Old copies could not be removed"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use wordperch_backup_storage_api::Trouble;

    use super::*;

    const NOW: i64 = 1_797_538_503;

    fn status(on: bool, sent: Option<i64>, tried_at: Option<i64>) -> Status {
        Status {
            address: "https://storage.example".to_owned(),
            bucket: "bucket".to_owned(),
            region: "synthetic-1".to_owned(),
            key_id: "SYNTHETIC".to_owned(),
            on,
            unconfirmed: false,
            last: sent.map(|made_at| Last {
                number: 1,
                copy: "copy".to_owned(),
                name: format!("backup-{made_at}"),
                made_at,
                sent_at: made_at,
                bytes: 1,
            }),
            gone_at: None,
            trouble: None,
            tried_at,
        }
    }

    #[test]
    fn a_backup_is_copied_once_and_a_failed_copy_waits() {
        let newest = Saved {
            name: format!("backup-{}", NOW - 60),
            origin: Origin::Nightly,
            at: NOW - 60,
            bytes: 1,
        };
        for (status, expected) in [
            (status(false, None, None), false),
            (status(true, None, None), true),
            (status(true, Some(NOW - 60), Some(NOW - 50)), false),
            (status(true, Some(NOW - 50), Some(NOW - 50)), false),
            (status(true, Some(NOW - 90_000), Some(NOW - 90_000)), true),
            (status(true, None, Some(NOW - 50)), false),
            (status(true, None, Some(NOW + 9_000)), true),
        ] {
            assert_eq!(due(&status, &newest, NOW), expected, "{status:?}");
        }
        let mut tried = status(true, None, Some(NOW - 50));
        for (trouble, wait) in [(None, AFTER_A_STOP), (Some(Problem::Unreachable), AGAIN)] {
            tried.trouble = trouble.map(|problem| Trouble {
                problem,
                since: NOW - 50,
            });
            assert!(!due(&tried, &newest, NOW - 51 + wait));
            assert!(due(&tried, &newest, NOW - 50 + wait));
        }
    }
}
