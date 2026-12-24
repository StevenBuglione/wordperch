use std::sync::{Arc, Weak};

use wordperch_plugins_api::host::{Host as _, NextChange};

use crate::Services;
use crate::api::Api;

async fn next_change<S: Services>(api: &Weak<Api<S>>, seen: Option<u64>) -> Option<NextChange> {
    let plugins = api.upgrade()?.plugin_host().await?;
    Some(plugins.next_change(seen))
}

async fn mend<S: Services>(api: &Weak<Api<S>>) -> Option<()> {
    let api = api.upgrade()?;
    if let Some(host) = crate::api::agents::started(&api).await {
        host.images.repair_after_a_plugin_change().await;
    }
    Some(())
}

async fn watch<S: Services>(api: Weak<Api<S>>) -> Option<()> {
    let mut seen = None;
    loop {
        seen = Some(next_change(&api, seen).await?.await?);
        mend(&api).await?;
    }
}

pub(super) fn spawn<S: Services>(api: &Arc<Api<S>>) {
    tokio::spawn(watch(Arc::downgrade(api)));
}
