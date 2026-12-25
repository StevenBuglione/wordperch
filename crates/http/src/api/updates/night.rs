use std::sync::Arc;
use std::time::Duration;

use wordperch_intelligence_api::tasks::store::now_ms;
use wordperch_jobs_api::Queue as _;
use wordperch_updates_api::{Updates as _, View};

use super::{asked, look, viewed};
use crate::Services;
use crate::api::Api;
use crate::api::marketplace::{night, quiet};

const SOON: Duration = Duration::from_mins(1);
const EVERY: Duration = Duration::from_mins(10);
const LOOK_EVERY: i64 = 6 * 60 * 60 * 1000;

pub(super) fn spawn<S: Services>(api: &Arc<Api<S>>) {
    if api.config.updates.is_none() {
        return;
    }
    let api = Arc::downgrade(api);
    tokio::spawn(async move {
        let mut wait = SOON;
        let mut told = None;
        loop {
            tokio::time::sleep(wait).await;
            wait = EVERY;
            let Some(api) = api.upgrade() else { return };
            let view = viewed(&api).await;
            let failed = view.failed_by_itself().map(|change| change.at);
            if failed != told {
                told = failed;
                api.alerts.look();
            }
            round(&api, view, now_ms()).await;
        }
    });
}

pub(super) async fn round<S: Services>(api: &Arc<Api<S>>, view: View, at: i64) -> bool {
    let looked = view.state.looked_at.map(|at| at.saturating_mul(1000));
    if view.by_itself() && looked.is_none_or(|looked| at - looked >= LOOK_EVERY) {
        look(api).await;
        return false;
    }
    let Some(version) = view.tonight(at.div_euclid(1000)).map(|offer| offer.version.clone()) else {
        return false;
    };
    if !night(at.div_euclid(1000)) || !quiet(api, at).await || busy(api).await {
        return false;
    }
    match asked(api, move |updates| updates.update(&version, true)).await {
        Ok(_) => {
            tracing::info!("the server updates itself while nobody uses it");
            true
        }
        Err(refusal) => {
            tracing::warn!(?refusal, "the server could not update itself tonight");
            false
        }
    }
}

async fn busy<S: Services>(api: &Arc<Api<S>>) -> bool {
    let moving = api.copies.moving() || api.backups.restoring().is_some() || api.updating.under_way();
    let working = api.db(|store| store.read(|db| Ok(S::Jobs::under_way(db)?))).await;
    moving || working.unwrap_or(true)
}
