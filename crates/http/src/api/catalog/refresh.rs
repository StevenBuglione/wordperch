use std::sync::Arc;

use rusqlite::Connection;
use wordperch_core::language::Language;
use wordperch_jobs_api::titles;
use wordperch_jobs_api::{Queue as _, Submission};
use wordperch_library_api::catalog::sync::{Sync as _, SyncState};
use wordperch_library_api::offline::DOWN;
use wordperch_library_provider_api::AgeLimit;
use wordperch_store::{Error, Store, now};

use super::format_checked;
use crate::Services;
use crate::api::Api;
use crate::api::account::Stop;
use crate::api::catalog_sync::KIND;

const FRESH_SECONDS: i64 = 15 * 60;
const EMPTY_FRESH_SECONDS: i64 = 60;
const RETRY_SECONDS: i64 = 120;
const STOPPED_BY_OWNER: &str = "cancelled";

struct Asked {
    connection: String,
    principal: String,
    subject: String,
    first: bool,
    limit: Option<AgeLimit>,
    now: i64,
}

pub(super) async fn refresh<S: Services>(
    api: &Arc<Api<S>>,
    connection: &str,
    principal: &str,
    limit: Option<AgeLimit>,
) -> Result<(), Stop> {
    let asked = Asked {
        connection: connection.to_owned(),
        principal: principal.to_owned(),
        subject: format!("{connection}/{principal}"),
        first: format_checked(api, connection, principal),
        limit,
        now: now(),
    };
    let id = wordperch_store::uuid()?;
    api.db(move |store| queue::<S>(store, &id, &asked, |db| due::<S>(db, &asked)))
        .await?;
    Ok(())
}

fn queue<S: Services>(
    store: &Store,
    id: &str,
    asked: &Asked,
    look: impl FnOnce(&Connection) -> Result<bool, Error>,
) -> Result<bool, Error> {
    if !store.read(look)? {
        return Ok(false);
    }
    store.write(|tx| submit_if_due::<S>(tx, id, asked))
}

fn due<S: Services>(db: &Connection, asked: &Asked) -> Result<bool, Error> {
    Ok(stale::<S>(db, asked)? && none_open::<S>(db, asked)?)
}

fn stale<S: Services>(db: &Connection, asked: &Asked) -> Result<bool, Error> {
    let last = S::LibraryCatalogSync::state(db, &asked.principal, &asked.connection)?;
    let upgraded = asked.first && S::LibraryCatalogSync::outdated(db, &asked.connection)?;
    Ok(!last.is_some_and(|last| synced_lately(&last, upgraded || last.limit != asked.limit, asked.now)))
}

fn none_open<S: Services>(db: &Connection, asked: &Asked) -> Result<bool, Error> {
    Ok(S::Jobs::open_state(db, KIND, &asked.subject)?.is_none())
}

fn submit_if_due<S: Services>(tx: &Connection, id: &str, asked: &Asked) -> Result<bool, Error> {
    if !due::<S>(tx, asked)? {
        return Ok(false);
    }
    let job = Submission {
        id,
        kind: KIND,
        subject: &asked.subject,
        title: titles::sync(Language::English),
        principal: Some(&asked.principal),
    };
    S::Jobs::submit(tx, job, asked.now)?;
    Ok(true)
}

fn synced_lately(last: &SyncState, outdated: bool, now: i64) -> bool {
    let fresh = if last.series_total == 0 {
        EMPTY_FRESH_SECONDS
    } else {
        FRESH_SECONDS
    };
    if !outdated && last.failure.is_none() && last.finished_at.is_some_and(|f| now - f < fresh) {
        return true;
    }
    let Some(failure) = &last.failure else {
        return false;
    };
    let wait = match failure.as_str() {
        STOPPED_BY_OWNER => FRESH_SECONDS,
        code if DOWN.contains(&code) => return false,
        _ => RETRY_SECONDS,
    };
    now - last.started_at < wait
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the test seeds the database directly")]
mod tests;
