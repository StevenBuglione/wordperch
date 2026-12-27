use super::super::Api;
use crate::Services;
use rusqlite::Connection;
use std::collections::HashSet;
use std::sync::Arc;
use wordperch_accounts_api::household::Household as _;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_folders_api::adding::{Adding as _, Leaving};
use wordperch_library_api::catalog::states::States as _;
use wordperch_library_api::offline::{Candidate, Offline as _};
use wordperch_library_api::showcase::Covers as _;
use wordperch_reading_api::edition::Edition as _;
use wordperch_reading_api::forget::Forget as _;
use wordperch_store::{Error, now};

use super::files::{Dirs, absent};
use super::lock;

fn continuing<S: Services>(db: &Connection) -> wordperch_store::Result<HashSet<String>> {
    let readers = S::AccountsReader::current_readers(db)?;
    let mut works = HashSet::new();
    for reader in readers {
        let states = S::LibraryCatalogStates::reading_states(db, &reader, None)?;
        works.extend(
            states
                .into_iter()
                .filter(|(_, s)| s.status == "reading")
                .map(|(w, _)| w),
        );
    }
    let mut digests = HashSet::new();
    for work in works {
        digests.extend(S::ReadingEdition::series_digests(db, &work)?);
    }
    Ok(digests)
}

fn cap<S: Services>(db: &Connection) -> wordperch_store::Result<i64> {
    let chosen = S::AccountsHousehold::setting(db, "offline_cache_gb")?;
    let gb = chosen
        .and_then(|v| v.parse::<i64>().ok())
        .filter(|gb| [1, 2, 5, 10, 20, 50, 100].contains(gb))
        .unwrap_or(5);
    Ok(gb * 1_000_000_000)
}

pub(in crate::api) fn clear<S: Services>(
    api: &Api<S>,
    db: &Connection,
    leaving: Leaving<'_>,
) -> wordperch_store::Result<()> {
    S::ReadingForget::let_text_go(db, leaving.digest)?;
    lock(&api.prepare.verified).retain(|_, verified| verified.digest != leaving.digest);
    let covers = leaving
        .books
        .iter()
        .try_for_each(|book| S::LibraryShowcase::forget(&api.config.assets, book));
    let sizes = leaving.books.iter().try_for_each(|book| api.prepare.sized.forget(book));
    let dirs = &api.prepare.dirs;
    let files = if leaving.file {
        absent(&dirs.converted(leaving.digest))
            .and_then(|()| absent(&dirs.pages(leaving.digest)))
            .and_then(|()| absent(&dirs.whole_covers(leaving.digest)))
    } else {
        Ok(())
    };
    covers
        .and(sizes)
        .and(files)
        .map_err(|_| Error::Internal("what was kept from a removed book could not be deleted"))
}

fn let_go<S: Services>(db: &Connection, dirs: &Dirs, original: &Candidate) -> wordperch_store::Result<()> {
    let kept = S::Adding::kept(db)?.contains(&original.sha256);
    if !kept && S::LibraryOffline::evict(db, original, now())? {
        drop(std::fs::remove_file(dirs.original::<S>(&original.sha256)));
        drop(std::fs::remove_file(dirs.converted(&original.sha256)));
        drop(absent(&dirs.whole_covers(&original.sha256)));
    }
    Ok(())
}

pub(in crate::api) async fn evict<S: Services>(api: &Arc<Api<S>>, keep: Option<&str>) {
    let _one = api.prepare.evicting.lock().await;
    let (state, keep) = (Arc::clone(api), keep.map(str::to_owned));
    let evicted = api
        .db(move |store| {
            let dirs = &state.prepare.dirs;
            let (candidates, used, cap) = store.write(|tx| {
                let now = now();
                S::LibraryOffline::reconcile(tx, &dirs.originals(), now)?;
                let mut protected = continuing::<S>(tx)?;
                protected.extend(keep.clone());
                let mut found = S::LibraryOffline::candidates(tx, &S::Adding::kept(tx)?)?;
                let used = found.iter().map(|original| original.bytes).sum::<i64>();
                found.retain(|original| !protected.contains(&original.sha256));
                Ok::<_, Error>((found, used, cap::<S>(tx)?))
            })?;
            let mut total = used;
            for candidate in candidates {
                if total <= cap {
                    break;
                }
                let _guard = lock(&state.prepare.originals_lock);
                let let_go = || store.write(|tx| let_go::<S>(tx, dirs, &candidate));
                if let Some(gone) = state.prepare.openings.unless_opening(&candidate.sha256, let_go) {
                    gone?;
                    total -= candidate.bytes;
                }
            }
            Ok(())
        })
        .await;
    if let Err(error) = evicted {
        tracing::warn!(%error, "Kept originals could not be evicted");
    }
}
