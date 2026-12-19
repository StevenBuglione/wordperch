#![expect(clippy::disallowed_methods, reason = "this SQL moves into its domain crate")]

use super::super::Api;
use crate::Services;
use rusqlite::{Connection, OptionalExtension as _};
use std::collections::HashSet;
use std::sync::Arc;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_library_api::catalog::states::States as _;
use wordperch_library_api::offline::Offline as _;
use wordperch_store::{Error, now};

use super::lock;

fn continuing<S: Services>(db: &Connection, connection: &str) -> wordperch_store::Result<HashSet<String>> {
    let readers: Vec<String> = db
        .prepare("SELECT id FROM library_reader WHERE active=1 AND connection_id=?")?
        .query_map([connection], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut works = HashSet::new();
    for reader in readers {
        let states = S::LibraryCatalogStates::reading_states(db, &reader, connection)?;
        works.extend(
            states
                .into_iter()
                .filter(|(_, s)| s.status == "reading")
                .map(|(w, _)| w),
        );
    }
    let mut digests = HashSet::new();
    let mut statement = db.prepare("SELECT DISTINCT source_sha256 FROM reading_edition WHERE series_id=?")?;
    for work in works {
        for sha in statement.query_map([work], |r| r.get::<_, String>(0))? {
            digests.insert(sha?);
        }
    }
    Ok(digests)
}

fn cap(db: &Connection) -> wordperch_store::Result<i64> {
    let chosen: Option<String> = db
        .query_row(
            "SELECT value FROM server_setting WHERE name='offline_cache_gb'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    let gb = chosen
        .and_then(|v| v.parse::<i64>().ok())
        .filter(|gb| [1, 2, 5, 10, 20, 50, 100].contains(gb))
        .unwrap_or(5);
    Ok(gb * 1_000_000_000)
}

pub(in crate::api) async fn evict<S: Services>(api: &Arc<Api<S>>, keep: Option<&str>) {
    let _one = api.prepare.evicting.lock().await;
    let (state, keep) = (api.clone(), keep.map(str::to_owned));
    let evicted = api
        .db(move |store| {
            let dirs = &state.prepare.dirs;
            let (candidates, used, cap) = store.write(|tx| {
                let now = now();
                S::LibraryOffline::reconcile(tx, &dirs.originals(), now)?;
                let connection = S::AccountsReader::active_connection(tx)?.unwrap_or_default();
                let mut protected = continuing::<S>(tx, &connection)?;
                protected.extend(keep.clone());
                Ok::<_, Error>((
                    S::LibraryOffline::candidates(tx, &protected)?,
                    S::LibraryOffline::used(tx)?,
                    cap(tx)?,
                ))
            })?;
            let mut total = used;
            for candidate in candidates {
                if total <= cap {
                    break;
                }
                let _guard = lock(&state.prepare.originals_lock);
                if store.write(|tx| Ok::<_, Error>(S::LibraryOffline::evict(tx, &candidate, now())?))? {
                    let _ = std::fs::remove_file(dirs.original::<S>(&candidate.sha256));
                    let _ = std::fs::remove_file(dirs.converted(&candidate.sha256));
                }
                total -= candidate.bytes;
            }
            Ok(())
        })
        .await;
    if let Err(error) = evicted {
        tracing::warn!(%error, "Kept originals could not be evicted");
    }
}
