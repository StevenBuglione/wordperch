#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;

use super::super::Api;
use super::super::account::Stop;
use super::super::book::Pick;
use super::super::catalog::Reader;
use crate::Services;
use std::sync::Arc;
use std::time::Duration;
use wordperch_library_api::{loans::Loans as _, offline::Offline as _, works::Works as _};
use wordperch_reading_api::prepared::Prepared as _;
use wordperch_store::{Error, now};

use super::{Purpose, ReadingCopy, lock, prepare, still};

pub(super) async fn offline_copy<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    purpose: Purpose,
) -> Result<Option<ReadingCopy>, Stop> {
    let (reader, book) = (reader.clone(), book.to_owned());
    let originals = api.prepare.dirs.originals();
    let copy = api
        .db(move |store| {
            store.write(|tx| {
                if !still::<S>(tx, &reader)? {
                    return Err(Error::Failure("sign_in_required"));
                }
                let now = now();
                S::LibraryLoans::expire(tx, now)?;
                let Some(title) = S::LibraryOffline::title(tx, &reader.grant.id, &book, now)? else {
                    return Ok(None);
                };
                let Some((edition, sha, version)) =
                    S::LibraryOffline::copy_of_reader(tx, &reader.grant.id, &book, &originals)?
                else {
                    return Ok(None);
                };
                S::LibraryOffline::read(tx, &sha, now)?;
                let work = S::LibraryWorks::canonical(tx, &book)?;
                S::ReadingPrepared::carry_over(tx, &reader.grant.id, &work, &edition, now, purpose.opens())?;
                let carried = S::ReadingPrepared::carry_places(tx, &reader.grant.id, &work, &edition)?;
                Ok(Some(ReadingCopy {
                    edition_id: edition,
                    title,
                    source_sha256: sha,
                    text_version: version,
                    layout: None,
                    place_notice: carried.place_notice(),
                    place_elsewhere: carried.elsewhere,
                }))
            })
        })
        .await?;
    let Some(mut copy) = copy else { return Ok(None) };
    if [
        wordperch_content::pdf::TEXT_VERSION,
        wordperch_content::comic::TEXT_VERSION,
    ]
    .contains(&copy.text_version.as_str())
    {
        copy.layout = super::pages::layout(api, &copy.source_sha256)
            .await
            .ok()
            .map(|l| l.name.to_owned());
    }
    Ok(Some(copy))
}

pub(in crate::api) async fn prepare_within<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    patience: Duration,
) {
    let key = format!("{}\n{book}", reader.grant.id);
    if !lock(&api.prepare.prefetching).insert(key.clone()) {
        return;
    }
    let (api, reader, book) = (Arc::clone(api), reader.clone(), book.to_owned());
    let work = tokio::spawn(async move {
        drop(Box::pin(prepare(&api, &reader, &book, Purpose::Background)).await);
        lock(&api.prepare.prefetching).remove(&key);
    });
    drop(tokio::time::timeout(patience, work).await);
}

pub(super) fn prefetch<S: Services>(api: &Arc<Api<S>>, reader: &Reader, book: &str) {
    let (api, reader, book) = (Arc::clone(api), reader.clone(), book.to_owned());
    tokio::spawn(async move {
        let Some(next) = super::super::browse::next_in_series(&api, &reader, &book).await else {
            return;
        };
        let key = format!("{}\n{next}", reader.grant.id);
        if !lock(&api.prepare.prefetching).insert(key.clone()) {
            return;
        }
        let (n, originals) = (next.clone(), api.prepare.dirs.originals());
        let kept = api
            .db(move |store| store.read(|db| Ok(S::LibraryOffline::copy(db, &n, &originals)?)))
            .await
            .ok()
            .flatten()
            .is_some();
        if kept {
            if let Ok(readable) = super::access::open(&api, &reader, &next, Pick::Reading).await {
                drop(super::access::close(&api, &reader, &next, &readable, Ok(())).await);
            }
        } else {
            drop(Box::pin(prepare(&api, &reader, &next, Purpose::NextInSeries)).await);
        }
        lock(&api.prepare.prefetching).remove(&key);
    });
}
