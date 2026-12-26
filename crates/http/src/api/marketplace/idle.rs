use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use wordperch_core::java;
use wordperch_intelligence_api::tasks::store::{StoreCalls as _, now_ms};
use wordperch_plugins_api::market::Market as _;
use wordperch_reading_api::stats::StatsCalls as _;

use super::updates;
use crate::Services;
use crate::api::Api;

const LOOK_EVERY: Duration = Duration::from_mins(10);
const BLOCKS_EVERY: Duration = Duration::from_hours(6);
const QUIET_FOR: i64 = 45 * 60 * 1000;
const NIGHT: std::ops::Range<i64> = 1..6;
const DAY_SECONDS: i64 = 86_400;

pub(super) fn spawn<S: Services>(api: &Arc<Api<S>>) {
    let api = Arc::downgrade(api);
    tokio::spawn(async move {
        let mut checked: Option<Instant> = None;
        let mut failed = BTreeSet::new();
        loop {
            let Some(api) = api.upgrade() else { return };
            if checked.is_none_or(|at| at.elapsed() >= BLOCKS_EVERY) {
                refresh_blocks(&api).await;
                checked = Some(Instant::now());
            }
            look(&api, now_ms(), &mut failed).await;
            drop(api);
            tokio::time::sleep(LOOK_EVERY).await;
        }
    });
}

async fn refresh_blocks<S: Services>(api: &Arc<Api<S>>) {
    if let Some(market) = api.plugin_market().await
        && let Err(why) = market.refresh_blocks().await
    {
        tracing::warn!(?why, "the plugin block lists could not be read");
    }
}

pub(in crate::api) fn night(seconds: i64) -> bool {
    let local = seconds + i64::from(java::system_offset(seconds));
    NIGHT.contains(&(local.rem_euclid(DAY_SECONDS) / 3600))
}

pub(super) async fn look<S: Services>(api: &Arc<Api<S>>, at: i64, failed: &mut BTreeSet<String>) -> bool {
    night(at.div_euclid(1000)) && round(api, at, failed).await
}

async fn round<S: Services>(api: &Arc<Api<S>>, at: i64, failed: &mut BTreeSet<String>) -> bool {
    let Some(plugins) = api.running_plugins().await else {
        return false;
    };
    if !plugins.market.automatic().unwrap_or(false) || !quiet(api, at).await {
        return false;
    }
    if Box::pin(updates::automatic(api, &plugins, failed)).await.is_err() {
        tracing::warn!("the overnight updates stopped early");
    }
    true
}

pub(in crate::api) async fn quiet<S: Services>(api: &Arc<Api<S>>, at: i64) -> bool {
    quiet_for(api, at, QUIET_FOR).await
}

pub(in crate::api) async fn quiet_for<S: Services>(api: &Arc<Api<S>>, at: i64, long: i64) -> bool {
    let since = at - long;
    if !api.activity.quiet_since(since.div_euclid(1000)) {
        return false;
    }
    let busy = api
        .db(move |store| {
            store.read(|db| Ok(S::ReadingStats::read_since(db, since)? || S::AiTaskStore::active_since(db, since)?))
        })
        .await;
    !busy.unwrap_or(true)
}
