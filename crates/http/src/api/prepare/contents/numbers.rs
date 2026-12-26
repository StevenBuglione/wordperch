use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use wordperch_content::contents::Contents;
use wordperch_intelligence_api::rules::numbers::{Numbers, RULE, Size};
use wordperch_intelligence_api::tasks::store::now_ms;
use wordperch_library_api::catalog::Catalog as _;
use wordperch_library_api::catalog::states::States as _;
use wordperch_reading_api::edition::Edition as _;
use wordperch_reading_api::printed::{Printed as _, Stretch};

use super::chapters::forget;
use super::read_and_keep;
use crate::Services;
use crate::api::Api;
use crate::api::marketplace::quiet_for;

const LOOK_EVERY: Duration = Duration::from_mins(5);
const BETWEEN: Duration = Duration::from_secs(5);
const QUIET_FOR: i64 = 5 * 60 * 1000;

async fn keep<S: Services>(api: &Arc<Api<S>>, edition: String, chapters: Option<Vec<Stretch>>) -> bool {
    let kept_for = edition.clone();
    let kept = api
        .db(move |store| store.write(|tx| S::ReadingPrinted::keep(tx, &edition, RULE, chapters.as_deref())))
        .await;
    if let Err(why) = &kept {
        tracing::warn!(?why, "a book's chapter numbers could not be kept");
    }
    forget(api, &kept_for);
    kept.is_ok()
}

async fn measured<S: Services>(api: &Arc<Api<S>>, edition: &str, contents: &Contents) -> Option<Vec<Stretch>> {
    let edition = edition.to_owned();
    let read = api.db(move |store| {
        store.read(|db| {
            let words = S::LibraryCatalogStates::section_words(db, &edition)?;
            let series = S::ReadingEdition::series(db, &edition)?.unwrap_or_default();
            let title = S::LibraryCatalog::title(db, &series)?;
            Ok((S::ReadingEdition::resource_lengths(db, &edition)?, words, title))
        })
    });
    let (lengths, words, title) = read.await.ok()?;
    let words: HashMap<&str, i64> = words.iter().map(|one| (one.href.as_str(), one.words)).collect();
    let sizes = lengths.iter().map(|(href, length)| Size {
        href,
        length: *length,
        words: words.get(href.as_str()).copied().unwrap_or(0),
    });
    Some(Numbers::of(Some(contents)).stretches(&title, &sizes.collect::<Vec<_>>()))
}

pub(super) async fn keep_chapters<S: Services>(api: &Arc<Api<S>>, edition: String, contents: &Contents) {
    if contents.is_empty() {
        return;
    }
    let asked = edition.clone();
    let looked = api
        .db(move |store| store.read(|db| S::ReadingPrinted::looked(db, &asked, RULE)))
        .await;
    if matches!(looked, Ok(None | Some(false))) {
        if let Some(chapters) = measured(api, &edition, contents).await {
            keep(api, edition, Some(chapters)).await;
        }
    }
}

pub(super) async fn next<S: Services>(api: &Arc<Api<S>>) -> bool {
    let wanted = api
        .db(|store| store.read(|db| S::ReadingPrinted::wanted_without(db, RULE)))
        .await;
    let Ok(Some(edition)) = wanted else {
        return false;
    };
    if !keep(api, edition.clone(), None).await {
        return false;
    }
    read_and_keep(Arc::clone(api), edition).await;
    true
}

pub(in crate::api::prepare) fn start<S: Services>(api: &Arc<Api<S>>) {
    let api = Arc::downgrade(api);
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(LOOK_EVERY).await;
            loop {
                let Some(api) = api.upgrade() else { return };
                if !quiet_for(&api, now_ms(), QUIET_FOR).await {
                    break;
                }
                if !next(&api).await {
                    return;
                }
                drop(api);
                tokio::time::sleep(BETWEEN).await;
            }
        }
    });
}
