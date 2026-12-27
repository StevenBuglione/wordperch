use std::sync::Arc;

use wordperch_contract::types::{HarnessInstall, MarketplaceProgress, PluginChange, PluginUpdate, PluginUpdateKind};
use wordperch_core::language::Language;
use wordperch_plugins_api::market::{Connector, Decision, Market as _};

use crate::Services;
use crate::api::Api;
use crate::api::account::Stop;
use crate::api::marketplace::items::{self, Known, Programs};
use crate::api::marketplace::{Plugins, refused};

#[derive(Debug, Clone)]
pub(in crate::api::marketplace) struct Row {
    pub(in crate::api::marketplace) shown: PluginUpdate,
    pub(in crate::api::marketplace) plugin: Option<PluginUpdate>,
    pub(in crate::api::marketplace) program: Option<PluginUpdate>,
    pub(in crate::api::marketplace) runs: Option<String>,
}

fn put_off(plugin: &PluginUpdate, program: &PluginUpdate) -> bool {
    let asking: Vec<&PluginUpdate> = [plugin, program]
        .into_iter()
        .filter(|part| !part.asks.is_empty())
        .collect();
    if asking.is_empty() {
        plugin.later || program.later
    } else {
        asking.iter().all(|part| part.later)
    }
}

fn joined(plugin: &PluginUpdate, program: &PluginUpdate) -> PluginUpdate {
    PluginUpdate {
        asks: [plugin.asks.as_slice(), program.asks.as_slice()].concat(),
        terms: program.terms.clone().or_else(|| plugin.terms.clone()),
        automatic: plugin.automatic && program.automatic,
        rejected: plugin.rejected || program.rejected,
        later: put_off(plugin, program),
        ..plugin.clone()
    }
}

impl Row {
    fn of_plugin(plugin: PluginUpdate, runs: Option<String>) -> Self {
        Self {
            shown: plugin.clone(),
            plugin: Some(plugin),
            program: None,
            runs,
        }
    }

    fn of_program(program: PluginUpdate) -> Self {
        Self {
            shown: program.clone(),
            plugin: None,
            runs: Some(program.id.clone()),
            program: Some(program),
        }
    }

    pub(super) fn of_both(plugin: PluginUpdate, program: PluginUpdate) -> Self {
        Self {
            shown: joined(&plugin, &program),
            runs: Some(program.id.clone()),
            plugin: Some(plugin),
            program: Some(program),
        }
    }

    pub(super) fn going_back(left: &PluginChange, runs: String) -> Self {
        let plugin = PluginUpdate {
            release: None,
            kind: left.kind,
            id: left.id.clone(),
            name: left.name.clone(),
            icon: left.icon.clone(),
            from: left.to.clone(),
            to: left.from.clone().unwrap_or_default(),
            registry: None,
            permissions: Vec::new(),
            asks: Vec::new(),
            terms: None,
            automatic: false,
            rejected: false,
            later: false,
            progress: None,
        };
        Self::of_plugin(plugin, Some(runs))
    }

    pub(super) fn part(&self, kind: PluginUpdateKind, id: &str) -> Option<&PluginUpdate> {
        let part = match kind {
            PluginUpdateKind::Plugin => self.plugin.as_ref(),
            PluginUpdateKind::Program => self.program.as_ref(),
        };
        part.filter(|part| part.id == id)
    }

    pub(super) fn parts(&self) -> impl Iterator<Item = &PluginUpdate> {
        self.plugin.iter().chain(&self.program)
    }

    pub(super) fn key(&self) -> String {
        let parts: Vec<String> = self
            .parts()
            .map(|part| format!("{:?} {} {}", part.kind, part.id, part.to))
            .collect();
        parts.join(" + ")
    }
}

fn phase<'a>(known: Option<&Known<'a>>) -> Option<&'a HarnessInstall> {
    known?.harness?.installing.as_ref()
}

pub(in crate::api::marketplace) fn underway<S: Services>(
    api: &Api<S>,
    programs: &Programs,
    program: &str,
) -> Option<(PluginUpdate, MarketplaceProgress)> {
    let underway = api.updating.underway(program)?;
    let progress = if underway.on_the_plugin {
        items::finishing()
    } else {
        items::installing(phase(programs.known(program).as_ref()))
    };
    Some((underway.shown, progress))
}

fn only_underway<S: Services>(api: &Api<S>, programs: &Programs, program: &str) -> Option<Row> {
    let (shown, progress) = underway(api, programs, program)?;
    Some(Row {
        shown: PluginUpdate {
            progress: Some(progress),
            ..shown
        },
        plugin: None,
        program: None,
        runs: Some(program.to_owned()),
    })
}

fn new_terms(vendor: &str, language: Language) -> String {
    match language {
        Language::English => format!("{vendor}'s terms changed. Read them before it updates."),
        Language::Spanish => format!("{vendor} cambió sus condiciones. Léelas antes de que se actualice."),
    }
}

pub(super) fn program_part<S: Services>(
    plugins: &Plugins<S>,
    programs: &Programs,
    connector: &Connector,
    language: Language,
) -> Result<Option<PluginUpdate>, Stop> {
    let kind = PluginUpdateKind::Program;
    let Some(known) = programs.known(&connector.program).filter(Known::updatable) else {
        return Ok(None);
    };
    let recipe = known.recipe;
    let changed = !recipe.approved && !programs.placed_by_owner(&recipe.id);
    let decision = plugins
        .market
        .decision(kind, &recipe.id, &recipe.version)
        .map_err(refused)?;
    let rejected = decision == Some(Decision::Rejected);
    let mending = programs.host.images.outlived_its_plugin(&recipe.id);
    Ok(Some(PluginUpdate {
        release: None,
        kind,
        id: recipe.id.clone(),
        name: connector.name.clone(),
        icon: connector.icon.clone(),
        from: known.version().unwrap_or_default(),
        to: recipe.version.clone(),
        registry: None,
        permissions: Vec::new(),
        asks: if changed {
            vec![new_terms(&recipe.vendor, language)]
        } else {
            Vec::new()
        },
        terms: changed.then(|| recipe.terms.clone()),
        automatic: !changed && (mending || (recipe.reviewed && !rejected)),
        rejected,
        later: decision == Some(Decision::Later),
        progress: phase(Some(&known)).map(|phase| items::installing(Some(phase))),
    }))
}

fn of_connector<S: Services>(
    api: &Api<S>,
    plugins: &Plugins<S>,
    programs: &Programs,
    connector: &Connector,
    plugin: Option<PluginUpdate>,
    language: Language,
) -> Result<Option<Row>, Stop> {
    let comes_with_it = plugin.is_some() && programs.host.recipes.brought_by_a_plugin(&connector.program);
    let offered = |part: &PluginUpdate| !comes_with_it && (part.from != part.to || !part.asks.is_empty());
    let part = program_part(plugins, programs, connector, language)?.filter(offered);
    let downloading = part.as_ref().and_then(|part| part.progress.clone());
    let mut row = match (plugin, part) {
        (Some(plugin), Some(program)) => Row::of_both(plugin, program),
        (Some(plugin), None) => Row::of_plugin(plugin, Some(connector.program.clone())),
        (None, Some(program)) => Row::of_program(program),
        (None, None) => return Ok(only_underway(api, programs, &connector.program)),
    };
    let progress = if let Some((shown, progress)) = underway(api, programs, &connector.program) {
        row.shown = shown;
        Some(progress)
    } else {
        let problem = api.updating.problem_of(&connector.program, &row, language);
        downloading.or_else(|| problem.map(|problem| items::stopped(Some(problem))))
    };
    row.shown.progress = progress;
    Ok(Some(row))
}

pub(in crate::api::marketplace) async fn read<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    programs: &Programs,
    language: Language,
) -> Result<Vec<Row>, Stop> {
    let mut changed = plugins.market.updates(language).await.map_err(refused)?;
    let mut of_ais = Vec::new();
    let connectors = plugins.market.connectors().map_err(refused)?;
    for connector in &connectors {
        let place = changed.iter().position(|update| update.id == connector.plugin);
        let plugin = place.map(|place| changed.remove(place));
        of_ais.extend(of_connector(api, plugins, programs, connector, plugin, language)?);
    }
    let mut being_swapped = api.updating.running();
    being_swapped.retain(|program| connectors.iter().all(|connector| connector.program != *program));
    for program in being_swapped {
        let Some(row) = only_underway(api, programs, &program) else {
            continue;
        };
        changed.retain(|update| update.id != row.shown.id);
        of_ais.push(row);
    }
    let plain = changed.into_iter().map(|plugin| Row::of_plugin(plugin, None));
    Ok(plain.chain(of_ais).collect())
}
