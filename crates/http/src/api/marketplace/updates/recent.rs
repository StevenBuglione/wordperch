use std::collections::BTreeMap;
use std::sync::Arc;

use wordperch_agents::host::AgentHost;
use wordperch_agents::images::{ImageReport, ProgramImages};
use wordperch_contract::types::{PluginChange, PluginChangeHow, PluginUpdateKind};
use wordperch_core::language::Language;
use wordperch_plugins_api::market::{Changed, Decision, Market as _};

use super::rows::Row;
use super::run;
use crate::Services;
use crate::api::Api;
use crate::api::account::Stop;
use crate::api::marketplace::items::Programs;
use crate::api::marketplace::{Plugins, conflict, not_found, refused};

const TOGETHER_SECONDS: u64 = 3600;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Ai {
    pub(super) plugin: String,
    pub(super) program: String,
    pub(super) name: String,
    pub(super) icon: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Event {
    pub(super) of: String,
    pub(super) parts: Vec<PluginChange>,
}

impl Event {
    fn takes(&self, change: &PluginChange) -> bool {
        self.parts.iter().all(|part| {
            part.kind != change.kind && part.how == change.how && part.at.abs_diff(change.at) <= TOGETHER_SECONDS
        })
    }

    pub(super) fn part(&self, kind: PluginUpdateKind) -> Option<&PluginChange> {
        self.parts.iter().find(|part| part.kind == kind)
    }

    fn shown(&self) -> Option<PluginChange> {
        let main = self.part(PluginUpdateKind::Plugin).or_else(|| self.parts.first())?;
        Some(PluginChange {
            can_go_back: self.parts.iter().all(|part| part.can_go_back),
            ..main.clone()
        })
    }
}

pub(super) fn joined(changes: Vec<PluginChange>, ais: &[Ai]) -> Vec<Event> {
    let mut events: Vec<Event> = Vec::new();
    let mut newest: BTreeMap<String, usize> = BTreeMap::new();
    for mut change in changes {
        let ai = ais.iter().find(|ai| match change.kind {
            PluginUpdateKind::Plugin => ai.plugin == change.id,
            PluginUpdateKind::Program => ai.program == change.id,
        });
        if let Some(ai) = ai {
            change.name.clone_from(&ai.name);
            change.icon.clone_from(&ai.icon);
        }
        let of = ai.map_or_else(|| change.id.clone(), |ai| ai.plugin.clone());
        let known = newest.get(&of).copied();
        if let Some(event) = known
            .and_then(|place| events.get_mut(place))
            .filter(|event| event.takes(&change))
        {
            event.parts.push(change);
            continue;
        }
        if known.is_some() || change.how == PluginChangeHow::WentBack {
            change.can_go_back = false;
        }
        newest.insert(of.clone(), events.len());
        events.push(Event {
            of,
            parts: vec![change],
        });
    }
    events
}

fn version(report: Option<&ImageReport>) -> Option<&str> {
    Some(report?.facts.as_ref()?.version.as_str())
}

fn kept(images: Option<&ProgramImages>, change: &PluginChange) -> bool {
    let Some(images) = images else { return false };
    let before = version(images.previous.as_ref());
    before.is_some() && before == change.from.as_deref()
}

async fn read<S: Services>(plugins: &Plugins<S>, programs: &Programs) -> Result<Vec<Event>, Stop> {
    let offers = plugins.market.offers(Language::English).await.map_err(refused)?.offers;
    let ais: Vec<Ai> = offers
        .into_iter()
        .filter_map(|offer| {
            Some(Ai {
                program: offer.program?,
                plugin: offer.item.id,
                name: offer.item.name,
                icon: offer.item.icon,
            })
        })
        .collect();
    let images = programs.host.images.images().await;
    let mut changes = plugins.market.recent().map_err(refused)?;
    for change in &mut changes {
        if change.kind == PluginUpdateKind::Program {
            change.can_go_back = change.how != PluginChangeHow::WentBack && kept(images.get(&change.id), change);
        }
    }
    Ok(joined(changes, &ais))
}

pub(super) async fn list<S: Services>(plugins: &Plugins<S>, programs: &Programs) -> Result<Vec<PluginChange>, Stop> {
    let events = read(plugins, programs).await?;
    Ok(events.iter().filter_map(Event::shown).collect())
}

fn nothing_before() -> Stop {
    conflict("no_earlier_version", "There's no earlier version to go back to.")
}

pub(in crate::api::marketplace) async fn back<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    kind: PluginUpdateKind,
    id: &str,
) -> Result<(), Stop> {
    let programs = Programs::read(api).await;
    let events = read(plugins, &programs).await?;
    let asked = |event: &Event| event.part(kind).is_some_and(|part| part.id == id);
    let of = events
        .iter()
        .find(|event| asked(event))
        .ok_or_else(not_found)?
        .of
        .clone();
    let newest = events.into_iter().find(|event| event.of == of);
    let event = newest
        .filter(|event| asked(event) && event.parts.iter().all(|part| part.can_go_back))
        .ok_or_else(nothing_before)?;
    let alone = |program: &&PluginChange| !programs.host.recipes.brought_by_a_plugin(&program.id);
    let program = event.part(PluginUpdateKind::Program).filter(alone);
    if let Some(program) = program {
        turn_round(&programs, &program.id).await?;
    }
    if let Some(plugin) = event.part(PluginUpdateKind::Plugin)
        && let Err(why) = plugins.market.go_back(&plugin.id).await
    {
        if let Some(program) = program {
            turn_round(&programs, &program.id).await?;
        }
        return Err(refused(why));
    }
    if let Some(plugin) = event.part(PluginUpdateKind::Plugin) {
        mend(api, plugins, programs.host, plugin)?;
    }
    program.map_or(Ok(()), |program| went_back(plugins, program))
}

fn mend<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    host: Arc<AgentHost>,
    left: &PluginChange,
) -> Result<(), Stop> {
    let connectors = plugins.market.connectors().map_err(refused)?;
    let connector = connectors.into_iter().find(|connector| connector.plugin == left.id);
    let Some(program) = connector.map(|connector| connector.program) else {
        return Ok(());
    };
    if host.images.outlived_its_plugin(&program) {
        let row = Row::going_back(left, program.clone());
        run::after_going_back(api, host, &row, program);
    }
    Ok(())
}

async fn turn_round(programs: &Programs, program: &str) -> Result<(), Stop> {
    match programs.host.images.rollback(program).await {
        Ok(Some(_)) => Ok(()),
        Ok(None) => Err(nothing_before()),
        Err(failure) => {
            tracing::warn!(problem = failure.message(), "an AI program could not go back");
            Err(nothing_before())
        }
    }
}

fn went_back<S: Services>(plugins: &Plugins<S>, program: &PluginChange) -> Result<(), Stop> {
    let (kind, rejected) = (PluginUpdateKind::Program, Some(Decision::Rejected));
    let decided = plugins.market.decide(kind, &program.id, &program.to, rejected);
    decided.map_err(refused)?;
    let change = Changed {
        kind,
        id: program.id.clone(),
        name: program.name.clone(),
        from: Some(program.to.clone()),
        to: program.from.clone().unwrap_or_default(),
        how: PluginChangeHow::WentBack,
    };
    plugins.market.note(&change).map_err(refused)
}

#[cfg(test)]
mod tests;
