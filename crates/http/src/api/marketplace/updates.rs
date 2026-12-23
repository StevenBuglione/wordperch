use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};

use wordperch_agents::updates::Outcome;
use wordperch_contract::types::{
    MarketplaceGet, MarketplaceProgress, PluginChangeHow, PluginUpdate, PluginUpdateFailure, PluginUpdateKind,
    PluginUpdates, PluginUpdatesStarted,
};
use wordperch_plugins_api::market::{Changed, Connector, Decision, Market as _};
use wordperch_plugins_api::registry::Error as Refusal;
use wordperch_store::Error;

use super::install::{self, End};
use super::items::{self, Programs};
use super::{Plugins, conflict, not_found, refused};
use crate::Services;
use crate::api::Api;
use crate::api::account::Stop;

#[derive(Debug, Default)]
pub(in crate::api) struct Updating(Mutex<BTreeMap<String, Option<String>>>);

impl Updating {
    fn held(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Option<String>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn begin(&self, program: &str) {
        self.held().insert(program.to_owned(), None);
    }

    fn end(&self, program: &str, problem: Option<String>) {
        if problem.is_some() {
            self.held().insert(program.to_owned(), problem);
        } else {
            self.held().remove(program);
        }
    }

    fn progress(&self, program: &str) -> Option<MarketplaceProgress> {
        let held = self.held();
        Some(match held.get(program)? {
            Some(problem) => items::stopped(Some(problem.clone())),
            None => items::installing(None),
        })
    }
}

pub(super) async fn list<S: Services>(api: &Arc<Api<S>>, plugins: &Plugins<S>) -> Result<PluginUpdates, Stop> {
    let programs = Programs::read(api).await;
    let available = available(api, plugins, &programs).await?;
    let mut recent = plugins.market.recent().map_err(refused)?;
    let images = programs.host.images.images().await;
    let mut seen = BTreeSet::new();
    let icons: BTreeMap<String, String> = connectors(plugins)?
        .into_iter()
        .map(|connector| (connector.program, connector.icon))
        .collect();
    for change in recent
        .iter_mut()
        .filter(|change| change.kind == PluginUpdateKind::Program)
    {
        let newest = seen.insert(change.id.clone());
        let kept = images.get(&change.id).is_some_and(|images| images.previous.is_some());
        change.can_go_back = newest && kept && change.how != PluginChangeHow::WentBack;
        if let Some(icon) = icons.get(&change.id) {
            change.icon.clone_from(icon);
        }
    }
    Ok(PluginUpdates {
        automatic: plugins.market.automatic().map_err(refused)?,
        available,
        recent,
    })
}

fn connectors<S: Services>(plugins: &Plugins<S>) -> Result<Vec<Connector>, Stop> {
    plugins.market.connectors().map_err(refused)
}

pub(super) async fn available<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    programs: &Programs,
) -> Result<Vec<PluginUpdate>, Stop> {
    let mut found = plugins.market.updates().await.map_err(refused)?;
    for connector in connectors(plugins)? {
        found.extend(program_update(api, plugins, programs, &connector)?);
    }
    Ok(found)
}

fn program_update<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    programs: &Programs,
    connector: &Connector,
) -> Result<Option<PluginUpdate>, Stop> {
    let kind = PluginUpdateKind::Program;
    let Some(known) = programs.known(&connector.program).filter(items::Known::updatable) else {
        return Ok(None);
    };
    let recipe = known.recipe;
    let changed = !recipe.approved && !programs.placed_by_owner(&recipe.id);
    let decision = plugins
        .market
        .decision(kind, &recipe.id, &recipe.version)
        .map_err(refused)?;
    let rejected = decision == Some(Decision::Rejected);
    let phase = known.harness.and_then(|harness| harness.installing.as_ref());
    let progress = phase
        .map(|phase| items::installing(Some(phase)))
        .or_else(|| api.updating.progress(&recipe.id));
    Ok(Some(PluginUpdate {
        kind,
        id: recipe.id.clone(),
        name: connector.name.clone(),
        icon: connector.icon.clone(),
        from: known.version().unwrap_or_default(),
        to: recipe.version.clone(),
        registry: None,
        permissions: Vec::new(),
        asks: if changed {
            vec![format!(
                "{}'s terms changed. Read them before it updates.",
                recipe.vendor
            )]
        } else {
            Vec::new()
        },
        terms: changed.then(|| recipe.terms.clone()),
        automatic: recipe.reviewed && !changed && !rejected,
        rejected,
        later: decision == Some(Decision::Later),
        progress,
    }))
}

fn wanted_by(update: &PluginUpdate) -> MarketplaceGet {
    MarketplaceGet {
        version: update.to.clone(),
        permissions: update.permissions.clone(),
        registry: update.registry.clone(),
        terms: None,
        allow: false,
    }
}

async fn find<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    programs: &Programs,
    kind: PluginUpdateKind,
    id: &str,
) -> Result<PluginUpdate, Stop> {
    let found = available(api, plugins, programs).await?;
    found
        .into_iter()
        .find(|update| update.kind == kind && update.id == id)
        .ok_or_else(not_found)
}

pub(super) async fn one<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    kind: PluginUpdateKind,
    id: &str,
    wanted: &MarketplaceGet,
) -> Result<(), Stop> {
    if kind == PluginUpdateKind::Plugin {
        let updated = plugins.market.get(id, wanted, PluginChangeHow::Owner).await;
        return updated.map(drop).map_err(refused);
    }
    let programs = Programs::read(api).await;
    let update = find(api, plugins, &programs, kind, id).await?;
    if update.to != wanted.version {
        return Err(conflict(
            "item_changed",
            "A newer version is available. Look at it again.",
        ));
    }
    if update.terms.is_some() && !(wanted.allow && update.terms == wanted.terms) {
        return Err(conflict("update_needs_approval", &update.asks.join(" ")));
    }
    begin(api, plugins, &programs, &update, wanted.terms.as_deref()).await
}

async fn begin<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    programs: &Programs,
    update: &PluginUpdate,
    terms: Option<&str>,
) -> Result<(), Stop> {
    let before = programs.host.images.last().get(&update.id).map(|record| record.at);
    plugins
        .market
        .decide(PluginUpdateKind::Program, &update.id, &update.to, None)
        .map_err(refused)?;
    api.updating.begin(&update.id);
    if let Err(stop) = install::request(programs, &update.id, terms).await {
        api.updating.end(&update.id, None);
        return Err(stop);
    }
    let (api, market, update) = (Arc::clone(api), plugins.market.clone(), update.clone());
    tokio::spawn(async move {
        let problem = match install::settled(&api, &update.id, before).await {
            End::Done(Outcome::Updated) => {
                note::<S>(&market, &update, PluginChangeHow::Owner);
                None
            }
            End::Done(_) => None,
            End::Failed(why) => {
                Some(why.unwrap_or_else(|| "The update didn't finish. The version you have still works.".to_owned()))
            }
            End::Lost => Some("The update stopped. The version you have still works.".to_owned()),
        };
        api.updating.end(&update.id, problem);
    });
    Ok(())
}

pub(super) fn note<S: Services>(market: &S::PluginMarket, update: &PluginUpdate, how: PluginChangeHow) {
    let change = Changed {
        kind: PluginUpdateKind::Program,
        id: update.id.clone(),
        name: update.name.clone(),
        from: Some(update.from.clone()),
        to: update.to.clone(),
        how,
    };
    if let Err(why) = market.note(&change) {
        tracing::warn!(?why, "an AI program's update could not be recorded");
    }
}

pub(super) async fn later<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    kind: PluginUpdateKind,
    id: &str,
    version: &str,
) -> Result<(), Stop> {
    let programs = Programs::read(api).await;
    let update = find(api, plugins, &programs, kind, id).await?;
    if update.to != version {
        return Err(conflict(
            "item_changed",
            "A newer version is available. Look at it again.",
        ));
    }
    if update.rejected {
        return Ok(());
    }
    plugins
        .market
        .decide(kind, id, version, Some(Decision::Later))
        .map_err(refused)
}

pub(super) async fn all<S: Services>(api: &Arc<Api<S>>, plugins: &Plugins<S>) -> Result<PluginUpdatesStarted, Stop> {
    let programs = Programs::read(api).await;
    let mut done = PluginUpdatesStarted {
        started: Vec::new(),
        failed: Vec::new(),
    };
    let found = available(api, plugins, &programs).await?;
    for update in found
        .into_iter()
        .filter(|update| update.asks.is_empty() && !update.rejected)
    {
        if update.kind == PluginUpdateKind::Program {
            begin(api, plugins, &programs, &update, None).await?;
            done.started.push(update.id);
            continue;
        }
        let wanted = wanted_by(&update);
        match plugins.market.get(&update.id, &wanted, PluginChangeHow::Owner).await {
            Ok(_) => done.started.push(update.id),
            Err(why) => done.failed.push(PluginUpdateFailure {
                id: update.id,
                name: update.name,
                problem: said(&why),
            }),
        }
    }
    Ok(done)
}

pub(super) fn said(why: &Refusal<Error>) -> String {
    match why {
        Refusal::Refused(why) => why.detail.clone(),
        Refusal::Store(_) => "The update couldn't be saved. The version you have still works.".to_owned(),
    }
}

pub(super) async fn automatic<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    failed: &mut BTreeSet<String>,
) -> Result<(), Stop> {
    let programs = Programs::read(api).await;
    for update in available(api, plugins, &programs).await? {
        let key = format!("{:?} {} {}", update.kind, update.id, update.to);
        if !update.automatic || update.later || failed.contains(&key) {
            continue;
        }
        if update.kind == PluginUpdateKind::Program {
            match programs.host.images.update_idle(&update.id).await {
                Some(Outcome::Updated) => note::<S>(&plugins.market, &update, PluginChangeHow::Automatic),
                Some(Outcome::WaitingForIdle) => {}
                Some(Outcome::Unchanged | Outcome::Failed) | None => {
                    failed.insert(key);
                }
            }
            continue;
        }
        let wanted = wanted_by(&update);
        let updated = plugins
            .market
            .get(&update.id, &wanted, PluginChangeHow::Automatic)
            .await;
        if let Err(why) = updated {
            tracing::warn!(plugin = update.id, why = said(&why), "a plugin could not update itself");
            failed.insert(key);
        }
    }
    Ok(())
}

pub(super) async fn back<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    kind: PluginUpdateKind,
    id: &str,
) -> Result<(), Stop> {
    if kind == PluginUpdateKind::Plugin {
        return plugins.market.go_back(id).await.map(drop).map_err(refused);
    }
    let connector = connectors(plugins)?.into_iter().find(|one| one.program == id);
    let connector = connector.ok_or_else(not_found)?;
    let host = crate::api::agents::current(api).await;
    let left = host.images.images().await.remove(id).unwrap_or_default();
    let version = |report: Option<wordperch_agents::images::ImageReport>| {
        report.and_then(|report| report.facts).map(|facts| facts.version)
    };
    let (from, to) = (version(left.current), version(left.previous));
    match host.images.rollback(id).await {
        Ok(Some(_)) => {}
        Ok(None) => return Err(not_found()),
        Err(failure) => {
            tracing::warn!(problem = failure.message(), "an AI program could not go back");
            return Err(conflict(
                "no_earlier_version",
                "There's no earlier version to go back to.",
            ));
        }
    }
    let program = PluginUpdateKind::Program;
    if let Some(from) = &from {
        let rejected = Some(Decision::Rejected);
        plugins.market.decide(program, id, from, rejected).map_err(refused)?;
    }
    let change = Changed {
        kind: program,
        id: id.to_owned(),
        name: connector.name,
        from,
        to: to.unwrap_or_default(),
        how: PluginChangeHow::WentBack,
    };
    plugins.market.note(&change).map_err(refused)
}
