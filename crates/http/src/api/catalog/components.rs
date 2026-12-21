use super::{Api, Arc, Services};
use wordperch_contract::types::PluginStatus;
use wordperch_kavita_api::client::Adapt as _;
use wordperch_library_api::members::{AdminLibraries, LibraryKind, Members as _};
use wordperch_plugins_api::host::Host as _;

pub(in crate::api) async fn endpoint<S: Services>(
    api: &Arc<Api<S>>,
    kind: &str,
    base: &str,
) -> Option<S::KavitaClient> {
    if kind == "kavita" {
        if api.config.plugins.native_kavita {
            return api.kavita(base);
        }
        let host = api.plugin_host().await?;
        return host
            .bundled_library(base, api.config.kavita_ca.as_deref())
            .await
            .map(S::KavitaClient::remote);
    }
    let id = kind.strip_prefix("wasm:")?;
    let host = api.plugin_host().await?;
    let provider = host.library_provider(id, base, api.config.kavita_ca.as_deref()).await?;
    Some(S::KavitaClient::remote(provider))
}

pub(in crate::api) async fn connection<S: Services>(
    api: &Arc<Api<S>>,
    connection: &str,
    base: Option<String>,
) -> Option<S::KavitaClient> {
    let base = base?;
    if !connection.starts_with("member-") {
        return endpoint(api, "kavita", &base).await;
    }
    let id = connection.to_owned();
    let kind = api
        .db(move |store| store.read(|db| Ok(S::LibraryMembers::provider(db, &id)?)))
        .await
        .ok()??;
    endpoint(api, &kind, &base).await
}

pub(in crate::api) async fn present<S: Services>(api: &Arc<Api<S>>, mut result: AdminLibraries) -> AdminLibraries {
    let plugins = api
        .plugin_host()
        .await
        .and_then(|host| host.list().ok())
        .unwrap_or_default();
    for info in plugins {
        if info.status == PluginStatus::Active
            && info
                .permissions
                .is_some_and(|p| p.iter().any(|s| s == "library:provide"))
        {
            result.kinds.push(LibraryKind {
                id: format!("wasm:{}", info.id),
                name: info.name,
                location: "Server address",
                example: "https://books.example.org",
                credential: Some("Administrator API key"),
                accounts: true,
            });
        }
    }
    for row in &mut result.libraries {
        if row.kind.starts_with("wasm:") && row.state == "connected" && !result.kinds.iter().any(|k| k.id == row.kind) {
            row.state = "unavailable";
        }
    }
    result
}
