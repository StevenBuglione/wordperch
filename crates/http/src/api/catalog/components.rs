use serde::Serialize;
use wordperch_contract::types::{PluginNeed, PluginStatus};
use wordperch_core::language::Language;
use wordperch_kavita_api::client::Adapt as _;
use wordperch_library_api::members::{AdminLibraries, AdminLibrary, LibraryKind, Members as _, kinds as built_in};
use wordperch_library_api::offline::PLUGIN_OFF;
use wordperch_plugins_api::host::{Host as _, KAVITA};

use super::super::marketplace::need;
use super::{Api, Arc, Services};

#[derive(Debug, Clone, Copy)]
pub(in crate::api) enum Unopened {
    PluginOff,
    Failed,
}

impl Unopened {
    pub(in crate::api) const fn or(self, code: &'static str) -> &'static str {
        match self {
            Self::PluginOff => PLUGIN_OFF,
            Self::Failed => code,
        }
    }
}

pub(in crate::api) fn plugin_of(kind: &str) -> Option<&str> {
    if kind.eq_ignore_ascii_case("kavita") {
        Some(KAVITA)
    } else {
        kind.strip_prefix("wasm:")
    }
}

pub(in crate::api) async fn endpoint<S: Services>(
    api: &Arc<Api<S>>,
    kind: &str,
    base: &str,
) -> Result<S::KavitaClient, Unopened> {
    let id = plugin_of(kind).ok_or(Unopened::Failed)?;
    let host = api.plugin_host().await.ok_or(Unopened::PluginOff)?;
    let ca = api.config.kavita_ca.as_deref();
    match host.library_provider(id, base, ca).await {
        Some(provider) => Ok(S::KavitaClient::remote(provider)),
        None if need(api, id, Language::English).await.is_some() => Err(Unopened::PluginOff),
        None => Err(Unopened::Failed),
    }
}

pub(in crate::api) async fn connection<S: Services>(
    api: &Arc<Api<S>>,
    connection: &str,
    base: Option<String>,
) -> Result<S::KavitaClient, Unopened> {
    let base = base.ok_or(Unopened::Failed)?;
    if !connection.starts_with("member-") {
        return endpoint(api, "kavita", &base).await;
    }
    let id = connection.to_owned();
    let kind = api
        .db(move |store| store.read(|db| Ok(S::LibraryMembers::provider(db, &id)?)))
        .await
        .ok()
        .flatten()
        .ok_or(Unopened::Failed)?;
    endpoint(api, &kind, &base).await
}

#[derive(Debug, Serialize)]
struct With<T> {
    #[serde(flatten)]
    it: T,
    #[serde(skip_serializing_if = "Option::is_none")]
    plugin: Option<PluginNeed>,
}

#[derive(Debug, Serialize)]
pub(in crate::api) struct Presented {
    libraries: Vec<With<AdminLibrary>>,
    kinds: Vec<With<LibraryKind>>,
}

pub(in crate::api) async fn present<S: Services>(
    api: &Arc<Api<S>>,
    listed: AdminLibraries,
    language: Language,
) -> Presented {
    let mut kinds = Vec::new();
    for it in built_in(language) {
        let plugin = match plugin_of(&it.id) {
            Some(id) => need(api, id, language).await,
            None => None,
        };
        kinds.push(With { it, plugin });
    }
    let provides = |permissions: &Vec<String>| permissions.iter().any(|one| one == "library:provide");
    let plugins = api.plugin_host().await.and_then(|host| host.list().ok());
    for info in plugins.unwrap_or_default() {
        let offers = info.permissions.as_ref().is_some_and(provides);
        if info.status == PluginStatus::Active && offers && info.id != KAVITA {
            let it = LibraryKind {
                id: format!("wasm:{}", info.id),
                name: info.name,
                location: language.pick("Server address", "Dirección del servidor"),
                example: "https://books.example.org",
                credential: Some(language.pick("Administrator API key", "Clave de API de administrador")),
                accounts: true,
            };
            kinds.push(With { it, plugin: None });
        }
    }
    let mut libraries = Vec::new();
    for mut it in listed.libraries {
        let plugin = match plugin_of(&it.kind) {
            Some(id) => need(api, id, language).await,
            None => None,
        };
        if plugin.is_some() && it.state == "connected" {
            it.state = "unavailable";
        }
        libraries.push(With { it, plugin });
    }
    Presented { libraries, kinds }
}
