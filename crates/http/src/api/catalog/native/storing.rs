use std::sync::Arc;
use std::time::{Duration, Instant};

use wordperch_folders_api::{NATIVE, NativeProvider as _};
use wordperch_library_api::catalog::sync::{Finish, Sync as _};
use wordperch_library_provider_api::{LibrarySection, SeriesListing};
use wordperch_store::{Result, now, now_millis};

use super::{Api, Services};

const SERIES_AT_ONCE: usize = 500;
const LONGEST_WRITE: Duration = Duration::from_millis(25);
const OTHERS_TURN: Duration = Duration::from_millis(2);

pub(super) async fn store<S: Services>(
    api: &Arc<Api<S>>,
    snapshot: &S::FolderProvider,
    principal: &str,
    sections: &[LibrarySection],
) -> Result<()> {
    let listed = Arc::new(snapshot.listings());
    let generation = now_millis();
    let mut changed = Vec::new();
    for from in (0..listed.len()).step_by(SERIES_AT_ONCE) {
        let (person, all) = (principal.to_owned(), Arc::clone(&listed));
        let found = api
            .db(move |store| {
                let part: &[SeriesListing] = all.get(from..all.len().min(from + SERIES_AT_ONCE)).unwrap_or_default();
                store.write(|tx| S::LibraryCatalogSync::store_listed(tx, &person, NATIVE, part, generation))
            })
            .await?;
        changed.extend(found);
        tokio::time::sleep(OTHERS_TURN).await;
    }
    changed.sort_unstable();
    if !changed.is_empty() {
        api.folders.set_namesakes_due(true);
    }
    let mut left: Vec<usize> = (0..listed.len())
        .filter(|&at| listed.get(at).is_some_and(|row| changed.binary_search(&row.id).is_ok()))
        .rev()
        .collect();
    while !left.is_empty() {
        let (person, all, books) = (principal.to_owned(), Arc::clone(&listed), snapshot.clone());
        left = api
            .db(move |store| store.write(|tx| store_some::<S>(tx, &person, &all, &books, left)))
            .await?;
        tokio::time::sleep(OTHERS_TURN).await;
    }
    let (person, total) = (principal.to_owned(), listed.len());
    let ids: Vec<String> = sections.iter().map(|section| section.id.clone()).collect();
    api.db(move |store| {
        store.write(|tx| {
            S::LibraryCatalogSync::begin(tx, &person, NATIVE, now())?;
            S::LibraryCatalogSync::totals(tx, &person, NATIVE, total, total)?;
            let finish = Finish {
                principal: &person,
                connection: NATIVE,
                generation,
                restricted: false,
                libraries: &ids,
            };
            Ok::<_, wordperch_store::Error>(S::LibraryCatalogSync::finish(tx, finish, now())?)
        })
    })
    .await?;
    if total > 0 && api.folders.namesakes_due() {
        api.db(|store| store.write(|tx| crate::api::tidy::join_namesakes::<S>(tx, now())))
            .await?;
        api.folders.set_namesakes_due(false);
    }
    Ok(())
}

fn store_some<S: Services>(
    tx: &rusqlite::Transaction<'_>,
    principal: &str,
    listed: &[SeriesListing],
    books: &S::FolderProvider,
    mut left: Vec<usize>,
) -> Result<Vec<usize>> {
    let begun = Instant::now();
    while begun.elapsed() < LONGEST_WRITE
        && let Some(row) = left.pop().and_then(|at| listed.get(at))
    {
        S::LibraryCatalogSync::store_books(tx, principal, NATIVE, row, &books.volumes(&row.id), now())?;
    }
    Ok(left)
}
