use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use wordperch_library_api::{offline::Offline as _, works::Works as _};
use wordperch_reading_api::prepared::Prepared as _;
use wordperch_store::{Error, now};

use super::{Purpose, ReadingCopy, StoreInput, lock, require_current};
use crate::Services;
use crate::api::Api;
use crate::api::account::Stop;
use crate::api::catalog::Reader;

const SAVES_AT_ONCE: u32 = 256;
const CLOSING: Duration = Duration::from_secs(10);

pub(in crate::api) struct Openings {
    saves: Arc<Semaphore>,
    unsaved: Mutex<HashMap<String, usize>>,
}

impl Default for Openings {
    fn default() -> Self {
        Self {
            saves: Arc::new(Semaphore::new(usize::try_from(SAVES_AT_ONCE).unwrap_or(1))),
            unsaved: Mutex::default(),
        }
    }
}

impl Openings {
    fn begin(&self, digest: &str) {
        *lock(&self.unsaved).entry(digest.to_owned()).or_default() += 1;
    }

    fn end(&self, digest: &str) {
        let mut unsaved = lock(&self.unsaved);
        if let Some(count) = unsaved.get_mut(digest) {
            *count -= 1;
            if *count == 0 {
                unsaved.remove(digest);
            }
        }
    }

    pub(in crate::api) fn unless_opening<T>(&self, digest: &str, act: impl FnOnce() -> T) -> Option<T> {
        let unsaved = lock(&self.unsaved);
        (!unsaved.contains_key(digest)).then(act)
    }
}

impl<S: Services> Api<S> {
    pub(crate) async fn close_openings(&self) {
        let saves = &self.prepare.openings.saves;
        if tokio::time::timeout(CLOSING, saves.acquire_many(SAVES_AT_ONCE))
            .await
            .is_err()
        {
            tracing::warn!("When books were last opened took more than ten seconds to keep");
        }
        saves.close();
    }
}

struct Opening {
    saving: OwnedSemaphorePermit,
    reader: Reader,
    work: String,
    edition: String,
    digest: String,
    purpose: Purpose,
}

pub(super) async fn settled<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    input: &StoreInput,
) -> Result<Option<ReadingCopy>, Stop> {
    let Some(edition) = input.existing.clone() else {
        return Ok(None);
    };
    let openings = Arc::clone(&api.prepare.openings);
    let Ok(saving) = Arc::clone(&openings.saves).try_acquire_owned() else {
        return Ok(None);
    };
    let (who, source, book) = (reader.clone(), input.source.clone(), book.to_owned());
    let (selected, digest, kept) = (input.selected.clone(), input.digest.clone(), edition.clone());
    let work = api
        .db(move |store| {
            openings.begin(&digest);
            let work = store.read(|db| {
                let Some(work) = S::LibraryWorks::settled(db, &selected, &digest, &kept)? else {
                    return Ok::<_, Error>(None);
                };
                require_current::<S>(db, &who)?;
                require_current::<S>(db, &source)?;
                let nothing_to_save = S::LibraryWorks::canonical(db, &book)? == work
                    && S::LibraryOffline::held(db, &digest)?
                    && S::ReadingPrepared::settled(db, &who.grant.id, &work, &kept)?;
                Ok(nothing_to_save.then_some(work))
            });
            if !matches!(work, Ok(Some(_))) {
                openings.end(&digest);
            }
            work
        })
        .await?;
    let Some(work) = work else { return Ok(None) };
    let copy = ReadingCopy {
        edition_id: edition.clone(),
        title: input.title.clone(),
        source_sha256: input.digest.clone(),
        text_version: input.text_version.clone(),
        layout: None,
        place_notice: None,
        place_elsewhere: None,
    };
    let opening = Opening {
        saving,
        reader: reader.clone(),
        work,
        edition,
        digest: input.digest.clone(),
        purpose: input.purpose,
    };
    tokio::spawn(keep_times(Arc::clone(api), opening));
    Ok(Some(copy))
}

async fn keep_times<S: Services>(api: Arc<Api<S>>, opening: Opening) {
    let Opening {
        saving,
        reader,
        work,
        edition,
        digest,
        purpose,
    } = opening;
    let file = digest.clone();
    let kept = api
        .db(move |store| {
            store.write(|tx| {
                let now = now();
                S::LibraryOffline::opened_again(tx, &file, now)?;
                let still_theirs = match require_current::<S>(tx, &reader) {
                    Ok(()) => true,
                    Err(Error::Failure(_)) => false,
                    Err(why) => return Err(why),
                };
                if purpose.opens() && still_theirs {
                    S::ReadingPrepared::opened_again(tx, &reader.grant.id, &work, &edition, now)?;
                }
                Ok::<_, Error>(())
            })
        })
        .await;
    match kept {
        Ok(()) => api.prepare.openings.end(&digest),
        Err(why) => tracing::warn!(%why, "When a book was last opened could not be kept"),
    }
    drop(saving);
}
