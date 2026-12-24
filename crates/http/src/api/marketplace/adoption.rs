use std::collections::BTreeSet;
use std::sync::Arc;

use wordperch_accounts_api::owner_readers::OwnerReaders as _;
use wordperch_accounts_api::vault::Vault as _;
use wordperch_agents::host::AgentHost;
use wordperch_agents::images::FileLedger;
use wordperch_agents::recipes::programs::PROGRAMS;
use wordperch_intelligence_api::settings::{Providers, SettingsCalls as _};
use wordperch_plugins_api::market::Market as _;
use wordperch_store::now;

use crate::Services;
use crate::api::Api;

const AI: &str = "intelligence";

pub(in crate::api) async fn adopt<S: Services>(api: &Arc<Api<S>>, market: &S::PluginMarket) {
    match market.adopt_waiting().await {
        Ok(adopted) if adopted.is_empty() => {}
        Ok(adopted) => tracing::info!(?adopted, "parts of the server already in use are now installed plugins"),
        Err(why) => tracing::warn!(
            ?why,
            "a part of the server in use could not become a plugin; trying again next start"
        ),
    }
    let programs = in_use(api).await;
    take_over::<S>(market, &programs).await;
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
    take_over::<S>(&market, &programs).await;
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
