//! The WebAssembly plugin host the front door runs while `WORDPERCH_RUST_PLUGINS` is on (M9, #269).
//!
//! It is built once Kotlin has migrated the database (the first time the child answers), from the plugins folder
//! Kotlin reads too (`WORDPERCH_PLUGINS_DIR`, else `plugins` in the state folder), reconciled and then watched. The
//! Kotlin child then runs no plugin and no automation round (`plugins` and `automations`), so only this host runs a
//! plugin. Slice 7c delivers readers' automations to its hooks; the plugin routes come with slice 6. With the
//! setting off nothing here is built, and Kotlin keeps every plugin and hook.

use std::sync::Arc;

use wordperch_plugins::{Host, Options, Services};

use super::Api;

/// The host, once built. A failed build is tried again by the next caller.
#[derive(Debug, Default)]
pub(super) struct Held(tokio::sync::OnceCell<Host>);

impl Api {
    /// The plugin host while the front door runs plugins, built on first use; `None` with the setting off or when it
    /// can't be built yet (the reason is logged).
    pub(super) async fn plugin_host(self: &Arc<Self>) -> Option<Host> {
        if !self.config.runs_plugins() {
            return None;
        }
        match self.plugins.0.get_or_try_init(|| build(self)).await {
            Ok(host) => Some(host.clone()),
            Err(why) => {
                tracing::warn!("the plugin host could not be built: {why}");
                None
            }
        }
    }
}

async fn build(api: &Arc<Api>) -> Result<Host, String> {
    let store = api.store().map_err(|e| e.to_string())?;
    let services = Services::new(store).map_err(|e| e.to_string())?;
    let folder = api.config.plugins.folder.clone();
    let options = Options::from_env();
    let host = tokio::task::spawn_blocking(move || Host::new(folder, services, options))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    // A plugin that fails to load is listed with its problem; the host runs the others.
    if let Err(why) = host.reconcile().await {
        tracing::warn!("the plugins folder could not be read: {why}");
    }
    host.watch();
    Ok(host)
}

/// Builds the host as soon as the Kotlin child answers, so plugins' schedules run from the start.
pub(super) fn start(api: &Arc<Api>) {
    if !api.config.runs_plugins() {
        return;
    }
    let api = api.clone();
    tokio::spawn(async move {
        let mut ready = api.upstream.ready_signal();
        if ready.wait_for(|ready| *ready).await.is_ok() {
            api.plugin_host().await;
        }
    });
}
