use std::sync::Arc;

use wordperch_contract::types::PluginStatus;
use wordperch_plugins_api::host::Host as _;
use wordperch_sources_api::{Installed, Sources as _};
use wordperch_store::Result;

use super::super::Api;
use super::looking::arrange;
use crate::Services;

fn installed<S: Services>(host: &S::PluginHost) -> Option<Vec<Installed>> {
    let plugins = host.list().ok()?.into_iter();
    let sources = plugins.map(|plugin| Installed {
        asks: host.looks_up(&plugin.id),
        on: plugin.status != PluginStatus::Disabled,
        id: plugin.id,
        name: plugin.name,
    });
    Some(sources.filter(|one| !one.asks.is_empty()).collect())
}

async fn arranged<S: Services>(api: &Arc<Api<S>>, first: bool) -> Result<()> {
    match api.plugin_host().await.and_then(|host| installed::<S>(&host)) {
        Some(installed) => arrange(api, installed, first).await,
        None => Ok(()),
    }
}

pub(super) async fn arrange_now<S: Services>(api: &Arc<Api<S>>, first: bool) -> Result<()> {
    let _one_at_a_time = api.people.arranging.lock().await;
    arranged(api, first).await
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::api) enum Word {
    AllItAsks,
    PluginOn,
    Off,
}

pub(in crate::api) async fn choose<S: Services>(api: &Arc<Api<S>>, id: &str, word: Word) -> Result<bool> {
    let _one_at_a_time = api.people.arranging.lock().await;
    let asks = match api.plugin_host().await {
        Some(host) => host.looks_up(id),
        None => Vec::new(),
    };
    if asks.is_empty() {
        return Ok(false);
    }
    let id = id.to_owned();
    api.db(move |store| {
        store.write(|tx| {
            match word {
                Word::AllItAsks => S::Sources::agree(tx, &id, &asks)?,
                Word::PluginOn => S::Sources::agree_at_first(tx, &id, &asks)?,
                Word::Off => S::Sources::withdraw(tx, &id)?,
            }
            Ok(())
        })
    })
    .await?;
    arranged(api, false).await?;
    api.people.agreed.notify_one();
    Ok(true)
}
