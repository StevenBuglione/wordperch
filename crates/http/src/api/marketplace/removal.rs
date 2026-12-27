use std::sync::Arc;

use axum::http::StatusCode;
use wordperch_accounts_api::owner_readers::OwnerReaders as _;
use wordperch_accounts_api::vault::Vault as _;
use wordperch_core::language::Language;
use wordperch_plugins_api::host::Host as _;
use wordperch_plugins_api::market::Market as _;
use wordperch_plugins_api::registry::Registries as _;
use wordperch_providers_api::accounts::Accounts as _;
use wordperch_providers_api::readers::ReaderProviders as _;
use wordperch_store::now;

use super::items::Programs;
use super::{Plugins, conflict, engine_failure, install, items, not_found, problem, refused};
use crate::Services;
use crate::api::Api;
use crate::api::account::Stop;
use crate::api::plugins::{blocking, host_failure};

const AI: &str = "intelligence";

pub(super) async fn remove<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    id: &str,
    sign_ins: Option<&str>,
) -> Result<(), Stop> {
    let offer = items::offer(plugins, id, None, Language::English)
        .await?
        .ok_or_else(not_found)?;
    if offer.item.installed.is_none() {
        if offer.item.missing != Some(true) {
            return Err(not_found());
        }
        let keep = sign_ins != Some("delete");
        return plugins.market.forget_missing(id, keep).map_err(refused);
    }
    let program = offer.program;
    let keep = match (sign_ins, &program) {
        (Some("keep"), _) | (None, None) => true,
        (Some("delete"), _) => false,
        _ => {
            return Err(problem(
                StatusCode::BAD_REQUEST,
                "sign_ins_choice_needed",
                "Say whether to keep or delete the sign-ins to it.",
            ));
        }
    };
    if let Some(program) = &program {
        let programs = Programs::read(api).await;
        let provider = programs.known(program).map(|known| known.provider);
        if let Some(provider) = provider {
            if !keep {
                delete_sign_ins(api, &programs, &provider).await?;
            }
            install::withdraw(&programs, program).await?;
            let forgotten = programs.host.images.forget(program).await;
            forgotten.map_err(|failure| engine_failure(&failure))?;
        }
    }
    let removed = plugins.host.uninstall(id, keep).await.map_err(host_failure)?;
    if !removed {
        return Err(not_found());
    }
    let (registries, plugin) = (plugins.registries.clone(), id.to_owned());
    blocking(move || registries.uninstalled(&plugin, !keep)).await?;
    plugins.market.forget_setup(id).map_err(refused)
}

async fn delete_sign_ins<S: Services>(api: &Arc<Api<S>>, programs: &Programs, provider: &str) -> Result<(), Stop> {
    let Some(runtime) = &programs.host.runtime else {
        return Err(conflict(
            "sign_ins_not_deleted",
            "The sign-ins can't be deleted while the AI sandbox isn't running. Try again later, or keep them.",
        ));
    };
    let accounts = crate::api::ai_accounts::accounts(api).await?;
    let wanted = provider.to_owned();
    let entry = api.db(move |_| Ok(accounts.get(&wanted).ok())).await?;
    let readers = api
        .db(|store| store.read(|db| S::AccountsOwnerReaders::list(db, now())))
        .await?;
    let readers: Vec<String> = readers.readers.into_iter().map(|reader| reader.id).collect();
    if let Some(entry) = entry {
        for reader in &readers {
            if let Err(error) = entry.connections.disconnect(reader).await {
                tracing::warn!(%error, "a reader's AI sign-in could not be ended with its provider");
            }
        }
    }
    let removed = runtime.remove_volumes_of(provider, &readers).await;
    let removed = removed.map_err(|failure| engine_failure(&failure))?;
    if !removed.unclear.is_empty() {
        tracing::warn!(
            volumes = removed.unclear.join(" "),
            "AI sign-ins from an earlier WordPerch version were left alone, because they belong to no reader here and \
             may be another WordPerch server's. If no other WordPerch server uses this Podman, remove each with: \
             podman volume rm <volume>"
        );
    }
    let provider = provider.to_owned();
    api.db(move |store| store.write(|tx| S::AccountsVault::remove_every(tx, AI, &provider, now())))
        .await?;
    Ok(())
}
