use std::sync::Arc;
use std::time::Duration;

use wordperch_content::contents::Contents;
use wordperch_intelligence_api::rules::numbers::{Numbers, RULE};
use wordperch_intelligence_api::tasks::store::now_ms;
use wordperch_reading_api::printed::{Begins, Printed as _};

use super::read_and_keep;
use crate::Services;
use crate::api::Api;
use crate::api::marketplace::quiet_for;

const LOOK_EVERY: Duration = Duration::from_mins(5);
const BETWEEN: Duration = Duration::from_secs(5);
const QUIET_FOR: i64 = 5 * 60 * 1000;

async fn keep<S: Services>(api: &Arc<Api<S>>, edition: String, chapters: Option<Vec<Begins>>) -> bool {
    let kept = api
        .db(move |store| store.write(|tx| S::ReadingPrinted::keep(tx, &edition, RULE, chapters.as_deref())))
        .await;
    if let Err(why) = &kept {
        tracing::warn!(?why, "a book's chapter numbers could not be kept");
    }
    kept.is_ok()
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
        let begins = Numbers::of(Some(contents)).begins().into_iter();
        let begins = begins.map(|(href, offset, number)| Begins { href, offset, number });
        keep(api, edition, Some(begins.collect())).await;
    }
}

pub(super) async fn next<S: Services>(api: &Arc<Api<S>>) -> bool {
    let wanted = api
        .db(|store| store.read(|db| S::ReadingPrinted::noted_without(db, RULE)))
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
