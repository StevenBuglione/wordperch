mod recent;
pub(super) mod rows;
mod run;
mod trying;

use std::collections::BTreeSet;
use std::sync::Arc;

use wordperch_contract::types::{
    MarketplaceGet, PluginChangeHow, PluginUpdate, PluginUpdateFailure, PluginUpdateKind, PluginUpdates,
    PluginUpdatesStarted,
};
use wordperch_core::language::Language;
use wordperch_plugins_api::market::{Decision, Market as _};

use super::items::Programs;
use super::{Plugins, conflict, not_found, refused};
use crate::Services;
use crate::api::Api;
use crate::api::account::Stop;
use rows::Row;
use run::{Night, Refused};

pub(super) use recent::back;
pub(in crate::api) use trying::Updating;

pub(super) async fn list<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    language: Language,
) -> Result<PluginUpdates, Stop> {
    let programs = Programs::read(api).await;
    let available = rows::read(api, plugins, &programs, language).await?;
    Ok(PluginUpdates {
        automatic: plugins.market.automatic().map_err(refused)?,
        available: available.into_iter().map(|row| row.shown).collect(),
        recent: recent::list(plugins, &programs).await?,
    })
}

fn newer() -> Stop {
    conflict("item_changed", "A newer version is available. Look at it again.")
}

fn agreed(row: &Row, kind: PluginUpdateKind, wanted: &MarketplaceGet) -> Result<(), Stop> {
    let of_plugin = kind == PluginUpdateKind::Plugin;
    let read = row.shown.terms.is_none() || (wanted.allow && row.shown.terms == wanted.terms);
    let both = row.program.as_ref().and(row.plugin.as_ref());
    let allowed = wanted.allow && of_plugin;
    let more = !allowed && both.is_some_and(|plugin| !plugin.asks.is_empty());
    if more || !read {
        return Err(conflict("update_needs_approval", &row.shown.asks.join(" ")));
    }
    let seen: BTreeSet<&String> = wanted.permissions.iter().collect();
    let changed = |plugin: &PluginUpdate| plugin.permissions.iter().collect::<BTreeSet<_>>() != seen;
    if of_plugin && both.is_some_and(changed) {
        return Err(conflict(
            "permissions_changed",
            "The plugin now asks for different permissions. Review them again.",
        ));
    }
    Ok(())
}

pub(super) async fn one<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    kind: PluginUpdateKind,
    id: &str,
    wanted: &MarketplaceGet,
) -> Result<(), Stop> {
    let programs = Programs::read(api).await;
    let rows = rows::read(api, plugins, &programs, Language::English).await?;
    let Some(row) = rows.into_iter().find(|row| row.part(kind, id).is_some()) else {
        if kind == PluginUpdateKind::Program {
            return Err(not_found());
        }
        let updated = plugins.market.get(id, wanted, PluginChangeHow::Owner).await;
        return updated.map(drop).map_err(refused);
    };
    this(api, plugins, &programs, &row, (kind, id, wanted)).await
}

pub(super) async fn this<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    programs: &Programs,
    row: &Row,
    (kind, id, wanted): (PluginUpdateKind, &str, &MarketplaceGet),
) -> Result<(), Stop> {
    if row.part(kind, id).is_none_or(|part| part.to != wanted.version) {
        return Err(newer());
    }
    agreed(row, kind, wanted)?;
    Ok(run::both(api, plugins, programs, row, Some(wanted)).await?)
}

pub(super) async fn of_plugin<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    programs: &Programs,
    plugin: &str,
) -> Result<Option<Row>, Stop> {
    let rows = rows::read(api, plugins, programs, Language::English).await?;
    let kind = PluginUpdateKind::Plugin;
    Ok(rows.into_iter().find(|row| row.part(kind, plugin).is_some()))
}

pub(super) async fn later<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    kind: PluginUpdateKind,
    id: &str,
    version: &str,
) -> Result<(), Stop> {
    let programs = Programs::read(api).await;
    let rows = rows::read(api, plugins, &programs, Language::English).await?;
    let found = rows.iter().find_map(|row| row.part(kind, id).map(|part| (row, part)));
    let (row, asked) = found.ok_or_else(not_found)?;
    if asked.to != version {
        return Err(newer());
    }
    for part in row.parts().filter(|part| !part.rejected) {
        let later = Some(Decision::Later);
        plugins
            .market
            .decide(part.kind, &part.id, &part.to, later)
            .map_err(refused)?;
    }
    Ok(())
}

pub(super) async fn all<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    language: Language,
) -> Result<PluginUpdatesStarted, Stop> {
    let programs = Programs::read(api).await;
    let mut done = PluginUpdatesStarted {
        started: Vec::new(),
        failed: Vec::new(),
    };
    let rows = rows::read(api, plugins, &programs, Language::English).await?;
    for row in rows
        .into_iter()
        .filter(|row| row.shown.asks.is_empty() && !row.shown.rejected)
    {
        match run::both(api, plugins, &programs, &row, None).await {
            Ok(()) => done.started.push(row.shown.id),
            Err(Refused::Plugin(why)) => done.failed.push(PluginUpdateFailure {
                id: row.shown.id,
                name: row.shown.name,
                problem: run::trouble(&why).words(language),
            }),
            Err(Refused::Other(stop)) => return Err(stop),
        }
    }
    Ok(done)
}

pub(super) async fn automatic<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    failed: &mut BTreeSet<String>,
) -> Result<(), Stop> {
    let programs = Programs::read(api).await;
    for row in rows::read(api, plugins, &programs, Language::English).await? {
        let key = row.key();
        if !row.shown.automatic || row.shown.later || failed.contains(&key) {
            continue;
        }
        if matches!(run::at_night(api, plugins, &programs, &row).await?, Night::Failed) {
            failed.insert(key);
        }
    }
    Ok(())
}
