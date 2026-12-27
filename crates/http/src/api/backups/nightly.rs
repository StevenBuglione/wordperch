use std::sync::Arc;

use crate::Services;
use crate::api::Api;
use wordperch_accounts_api::owner::Owner as _;
use wordperch_core::java::system_offset;
use wordperch_core::language::Language;
use wordperch_jobs_api::backup::{self, Clock};
use wordperch_jobs_api::titles;
use wordperch_jobs_api::{Backup as _, Queue as _, Submission};
use wordperch_store::now;

pub(in crate::api) async fn queue<S: Services>(api: &Arc<Api<S>>) {
    if !api.config.upkeep.nightly_backups || !api.backups.time_to_look() {
        return;
    }
    let up = i64::try_from(api.started.elapsed().as_secs()).unwrap_or(i64::MAX);
    let now = now();
    if let Err(error) = look(api, clock(now, system_offset(now), up)).await {
        tracing::warn!(%error, "The nightly backup could not be queued");
    }
}

pub(in crate::api) async fn back_up_now<S: Services>(api: &Arc<Api<S>>) -> wordperch_store::Result<()> {
    let id = wordperch_store::uuid()?;
    api.db(move |store| store.write(|tx| Ok(S::Jobs::submit(tx, nightly(&id), now())?)))
        .await?;
    crate::api::jobs::wake();
    Ok(())
}

fn nightly(id: &str) -> Submission<'_> {
    Submission {
        id,
        kind: backup::KIND,
        subject: backup::NIGHTLY_SUBJECT,
        title: titles::nightly_backup(Language::English),
        principal: None,
    }
}

fn clock(now: i64, offset: i32, up: i64) -> Clock {
    let local = now + i64::from(offset);
    Clock {
        now,
        hour: local.rem_euclid(86_400) / 3_600,
        up,
    }
}

async fn look<S: Services>(api: &Arc<Api<S>>, clock: Clock) -> wordperch_store::Result<bool> {
    let directory = api.config.backups.clone();
    api.db(move |store| {
        if !S::Jobs::due(&S::Jobs::list_saved(&directory), clock) {
            return Ok(false);
        }
        let id = wordperch_store::uuid()?;
        store.write(|tx| submit::<S>(tx, &id, clock.now))
    })
    .await
}

fn submit<S: Services>(tx: &rusqlite::Transaction<'_>, id: &str, now: i64) -> wordperch_store::Result<bool> {
    let owned = S::AccountsOwner::name(tx)?.is_some();
    let busy = S::Jobs::open_state(tx, backup::KIND, backup::SUBJECT)?.is_some();
    let wanted = S::Jobs::wants(tx, backup::KIND, backup::NIGHTLY_SUBJECT, backup::NIGHTLY_REST, now)?;
    if !owned || busy || !wanted {
        return Ok(false);
    }
    S::Jobs::submit(tx, nightly(id), now)?;
    Ok(true)
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed and read the database directly")]
mod tests;
