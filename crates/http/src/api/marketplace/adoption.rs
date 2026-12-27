use std::collections::BTreeSet;
use std::sync::Arc;

use rusqlite::Connection;
use wordperch_accounts_api::owner_readers::OwnerReaders as _;
use wordperch_accounts_api::vault::Vault as _;
use wordperch_agents::host::AgentHost;
use wordperch_agents::images::FileLedger;
use wordperch_agents::recipes::programs::PROGRAMS;
use wordperch_backup_storage_api::Choices as _;
use wordperch_contract::types::{MarketplaceState, PluginNeed};
use wordperch_core::language::Language;
use wordperch_intelligence_api::settings::{Providers, SettingsCalls as _};
use wordperch_library_api::members::Members as _;
use wordperch_plugins_api::host::{KAVITA, S3_STORAGE, VOICE_SERVICE};
use wordperch_plugins_api::market::Market as _;
use wordperch_store::now;
use wordperch_voice_api::Choices as _;

use crate::Services;
use crate::api::Api;
use crate::api::plugins::blocking;

const AI: &str = "intelligence";

pub(in crate::api) async fn adopt<S: Services>(api: &Arc<Api<S>>, market: &S::PluginMarket) {
    mark_parts(api, market).await;
    move_parts::<S>(market).await;
    let programs = in_use(api).await;
    take_over::<S>(market, &programs).await;
}

async fn mark_parts<S: Services>(api: &Arc<Api<S>>, market: &S::PluginMarket) {
    let parts = match parts_in_use(api).await {
        Ok(parts) => parts,
        Err(error) => {
            tracing::warn!(%error, "the parts of the server in use could not be read");
            return;
        }
    };
    if let Err(why) = market.settle(&parts) {
        tracing::warn!(
            ?why,
            "the parts of the server in use could not be marked; trying again next start"
        );
    }
}

async fn move_parts<S: Services>(market: &S::PluginMarket) {
    match market.adopt_waiting().await {
        Ok(adopted) if adopted.is_empty() => {}
        Ok(adopted) => tracing::info!(?adopted, "parts of the server already in use are now installed plugins"),
        Err(why) => tracing::warn!(
            ?why,
            "a part of the server in use could not become a plugin; trying again next start"
        ),
    }
}

async fn parts_in_use<S: Services>(api: &Arc<Api<S>>) -> wordperch_store::Result<[(&'static str, bool); 3]> {
    let bound = api.config.kavita_url.is_some();
    api.db(move |store| {
        store.read(|db| {
            let [kavita, storage, voice] = parts_used::<S>(db);
            Ok([
                (KAVITA, bound || kavita?),
                (S3_STORAGE, storage?),
                (VOICE_SERVICE, voice?),
            ])
        })
    })
    .await
}

fn parts_used<S: Services>(db: &Connection) -> [wordperch_store::Result<bool>; 3] {
    [
        S::LibraryMembers::libraries(db, true)
            .map(|found| {
                let mut libraries = found.libraries.iter();
                libraries.any(|library| library.first || library.kind == "kavita")
            })
            .map_err(Into::into),
        S::BackupStorage::status(db).map(|set| set.is_some()),
        S::VoiceChoices::service(db).map(|set| set.is_some()),
    ]
}

pub fn copies_stop_with_a_restore<S: Services>(db: &Connection) -> wordperch_store::Result<bool> {
    S::BackupStorage::restored(db)
}

pub fn parts_in_a_backup<S: Services>(db: &Connection) -> Vec<&'static str> {
    let used = parts_used::<S>(db).map(|found| found.unwrap_or(false));
    [KAVITA, S3_STORAGE, VOICE_SERVICE]
        .into_iter()
        .zip(used)
        .filter_map(|(id, used)| used.then_some(id))
        .collect()
}

pub(in crate::api) async fn need<S: Services>(api: &Arc<Api<S>>, id: &str, language: Language) -> Option<PluginNeed> {
    let nothing = || PluginNeed {
        id: id.to_owned(),
        name: id.to_owned(),
        state: MarketplaceState::Failed,
        problem: Some(
            language
                .pick(
                    "The server couldn't start its plugins.",
                    "El servidor no pudo iniciar sus complementos.",
                )
                .to_owned(),
        ),
    };
    let Some(market) = api.plugin_market().await else {
        return Some(nothing());
    };
    let wanted = id.to_owned();
    blocking(move || market.need(&wanted, language))
        .await
        .unwrap_or_else(|_| Some(nothing()))
}

pub(in crate::api) async fn adopt_signed_in<S: Services>(api: &Arc<Api<S>>, host: &AgentHost) {
    let (Some(runtime), Some(market)) = (&host.runtime, api.plugin_market().await) else {
        return;
    };
    let readers = readers(api).await;
    let mut programs = Vec::new();
    for program in &PROGRAMS {
        if runtime
            .has_volumes_of(&program.provider, &readers)
            .await
            .unwrap_or(false)
        {
            programs.push(program.id.to_string());
        }
    }
    Box::pin(take_over::<S>(&market, &programs)).await;
}

pub(in crate::api) async fn readers<S: Services>(api: &Arc<Api<S>>) -> Vec<String> {
    let listed = api
        .db(|store| store.read(|db| S::AccountsOwnerReaders::list(db, now())))
        .await;
    match listed {
        Ok(listed) => listed.readers.into_iter().map(|reader| reader.id).collect(),
        Err(error) => {
            tracing::warn!(%error, "the readers whose AI sign-ins are kept could not be listed");
            Vec::new()
        }
    }
}

pub(in crate::api) fn connected_programs<S: Services>(market: &S::PluginMarket) -> Option<BTreeSet<String>> {
    let connectors = market.connectors().ok()?;
    Some(connectors.into_iter().map(|connector| connector.program).collect())
}

pub(in crate::api) async fn providers<S: Services>(api: &Arc<Api<S>>) -> Providers {
    let set = api.config.ai.providers.clone();
    let Some(market) = api.plugin_market().await else {
        return set;
    };
    let Some(connected) = connected_programs::<S>(&market) else {
        return set;
    };
    let offered = |provider: &str| {
        PROGRAMS
            .iter()
            .any(|program| program.provider == provider && connected.contains(program.id.as_ref()))
    };
    Providers {
        claude: offered("claude"),
        codex: offered("codex"),
        openrouter: set.openrouter.filter(|_| offered("openrouter")),
    }
}

async fn take_over<S: Services>(market: &S::PluginMarket, programs: &[String]) {
    if programs.is_empty() {
        return;
    }
    match market.adopt(programs).await {
        Ok(adopted) if adopted.is_empty() => {}
        Ok(adopted) => tracing::info!(?adopted, "AI programs already in use are now installed plugins"),
        Err(why) => tracing::warn!(
            ?why,
            "AI programs in use could not become plugins; trying again next start"
        ),
    }
}

async fn in_use<S: Services>(api: &Arc<Api<S>>) -> Vec<String> {
    let listed = &api.config.ai.providers;
    let mut providers = BTreeSet::new();
    providers.extend(listed.claude.then(|| "claude".to_owned()));
    providers.extend(listed.codex.then(|| "codex".to_owned()));
    providers.extend(listed.openrouter.is_some().then(|| "openrouter".to_owned()));
    let kept = api
        .db(|store| {
            store.read(|db| {
                let mut kept = S::AiSettings::chosen_providers(db)?;
                kept.extend(S::AccountsVault::providers(db, AI)?);
                Ok(kept)
            })
        })
        .await;
    match kept {
        Ok(kept) => providers.extend(kept),
        Err(error) => tracing::warn!(%error, "the AI accounts in use could not be read"),
    }
    let built = FileLedger::new(&api.config.state.join("agent-images.json")).programs();
    PROGRAMS
        .iter()
        .filter(|program| {
            let named = |known: &String| *known == program.id;
            providers.contains(program.provider.as_ref()) || built.iter().any(named)
        })
        .map(|program| program.id.to_string())
        .collect()
}
