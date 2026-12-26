use std::path::PathBuf;
use std::sync::Arc;

use wordperch_plugins_api::folders::Lent;
use wordperch_plugins_api::host::{Host as _, HostError};
use wordperch_plugins_api::library::Library;
use wordperch_plugins_api::market::Market as _;
use wordperch_plugins_api::registry::Registries as _;
use wordperch_store::Error;

use super::Plugins;
use super::library::Books;
use crate::Services;
use crate::api::{Api, ApiConfig};

pub(in crate::api) fn lent(config: &ApiConfig) -> Lent {
    let mut never = vec![
        config.state.clone(),
        config.backups.clone(),
        config.plugins.folder.clone(),
    ];
    never.extend(config.key_file.clone());
    Lent {
        root: config.shared.clone(),
        never,
    }
}

type HostFailure = HostError<Error>;
type HostServices<S> =
    <<S as Services>::PluginHost as wordperch_plugins_api::host::Host<wordperch_store::Sqlite>>::Services;

pub(super) async fn build<S: Services>(api: &Arc<Api<S>>) -> Result<Plugins<S>, String> {
    opened_with(api, S::PluginHost::open).await
}

async fn opened_with<S: Services>(
    api: &Arc<Api<S>>,
    open: impl FnOnce(PathBuf, HostServices<S>) -> Result<S::PluginHost, HostFailure> + Send + 'static,
) -> Result<Plugins<S>, String> {
    let store = api.store().map_err(|e| e.to_string())?;
    let books = Arc::new(Books::new::<S>(Arc::clone(&store)));
    let library: Arc<dyn Library> = Arc::<Books>::clone(&books);
    let services = S::PluginHost::services(Arc::clone(&store), Some(library), lent(&api.config))?;
    let weak = Arc::downgrade(api);
    let registries = S::PluginRegistries::new(Arc::clone(&store))
        .map_err(|failure| failure.detail)?
        .with_owner_key(Arc::new(move || weak.upgrade().and_then(|api| api.aead())));
    let folder = api.config.plugins.folder.clone();
    let host = tokio::task::spawn_blocking(move || open(folder, services))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let shelf = api.config.plugins.shelf.clone();
    let market = S::PluginMarket::new(store, host.clone(), registries.clone(), shelf);
    if let Err(why) = host.reconcile().await {
        tracing::warn!(%why, "the plugins folder could not be read");
    }
    host.watch();
    crate::api::marketplace::adopt(api, &market).await;
    Ok(Plugins {
        host,
        registries,
        market,
        books,
    })
}

#[cfg(test)]
pub(in crate::api) async fn with_drafts(api: &Arc<Api<crate::Tested>>) {
    let open = |folder, services| {
        let options = wordperch_plugins::Options::default().for_tests();
        wordperch_plugins::Host::new(folder, services, options).map_err(Into::into)
    };
    let plugins = Box::pin(opened_with(api, open))
        .await
        .unwrap_or_else(|why| panic!("{why}"));
    assert!(api.plugins.0.set(plugins).is_ok(), "the plugins were already open");
}
