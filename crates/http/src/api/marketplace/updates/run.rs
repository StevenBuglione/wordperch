use std::sync::Arc;

use wordperch_agents::host::AgentHost;
use wordperch_agents::updates::{Outcome, Repair};
use wordperch_contract::types::{MarketplaceGet, PluginChangeHow, PluginUpdate, PluginUpdateKind};
use wordperch_plugins_api::market::{Changed, Market as _};
use wordperch_plugins_api::registry::Error as Refusal;
use wordperch_store::Error;

use super::rows::{self, Row};
use crate::Services;
use crate::api::Api;
use crate::api::account::Stop;
use crate::api::marketplace::install::{self, End};
use crate::api::marketplace::items::{self, Programs};
use crate::api::marketplace::{Plugins, refused};

const STILL_WORKS: &str = "The version you have still works.";
const CANCELLED: &str = "The update was cancelled.";
const UNFINISHED: &str = "The update didn't finish.";

pub(in crate::api::marketplace) fn said(why: &Refusal<Error>) -> String {
    match why {
        Refusal::Refused(why) => why.detail.clone(),
        Refusal::Store(_) => format!("The update couldn't be saved. {STILL_WORKS}"),
    }
}

fn wanted_by(plugin: &PluginUpdate, how: PluginChangeHow) -> MarketplaceGet {
    MarketplaceGet {
        receipt: plugin.release.as_ref().map(|release| release.receipt.clone()),
        version: plugin.to.clone(),
        permissions: plugin.permissions.clone(),
        registry: plugin.registry.clone(),
        terms: None,
        allow: how == PluginChangeHow::Owner,
    }
}

enum Program {
    Updated,
    Same,
    Waits,
    Failed(String),
}

impl Program {
    fn after(end: End) -> Self {
        match end {
            End::Done(Outcome::Updated) => Self::Updated,
            End::Done(Outcome::WaitingForIdle) => Self::Waits,
            End::Done(Outcome::Unchanged | Outcome::Failed) => Self::Same,
            End::Failed(why) => {
                let why = why.unwrap_or_else(|| UNFINISHED.to_owned());
                Self::Failed(format!("{why} {STILL_WORKS}"))
            }
            End::Lost => Self::Failed(format!("The update stopped. {STILL_WORKS}")),
        }
    }
}

async fn repaired(host: &AgentHost, program: &str) -> Result<(), String> {
    let record = match host.images.repair(program).await {
        Repair::Unneeded | Repair::Repaired => return Ok(()),
        Repair::Cancelled => return Err(CANCELLED.to_owned()),
        Repair::NotAllowed => return Err(UNFINISHED.to_owned()),
        Repair::Failed(record) => record,
    };
    tracing::warn!(program, reasons = ?record.reasons, "an AI program could not be prepared for its plugin");
    let vendor = host.recipes.program(program).map(|known| known.vendor.to_string());
    let why = items::why(&record, vendor.as_deref().unwrap_or("the vendor"));
    Err(why.unwrap_or_else(|| UNFINISHED.to_owned()))
}

async fn mended(host: &AgentHost, program: &str) -> Program {
    match repaired(host, program).await {
        Ok(()) => Program::Updated,
        Err(why) => Program::after(End::Failed(Some(why))),
    }
}

struct Turn<'a, S: Services> {
    api: &'a Arc<Api<S>>,
    market: &'a S::PluginMarket,
    program: &'a PluginUpdate,
    number: u64,
    how: PluginChangeHow,
}

impl<S: Services> Turn<'_, S> {
    async fn note(&self) {
        let host = crate::api::agents::current(self.api).await;
        if host.recipes.brought_by_a_plugin(&self.program.id) {
            return;
        }
        let change = Changed {
            kind: PluginUpdateKind::Program,
            id: self.program.id.clone(),
            name: self.program.name.clone(),
            from: Some(self.program.from.clone()),
            to: self.program.to.clone(),
            how: self.how,
        };
        if let Err(why) = self.market.note(&change) {
            tracing::warn!(?why, "an AI program's update could not be recorded");
        }
    }

    async fn undo(&self) {
        let host = crate::api::agents::current(self.api).await;
        if let Err(why) = host.images.rollback(&self.program.id).await {
            tracing::warn!(
                problem = why.message(),
                "an AI program could not return to the version its plugin runs"
            );
            self.note().await;
        }
    }

    async fn plugin(&self, plugin: &PluginUpdate) -> Result<(), String> {
        if !self.api.updating.reach_the_plugin(&self.program.id, self.number) {
            return Err(CANCELLED.to_owned());
        }
        let wanted = wanted_by(plugin, self.how);
        let updated = self.market.get(&plugin.id, &wanted, self.how).await;
        updated.map(drop).map_err(|why| said(&why))
    }

    async fn then_the_plugin(&self, plugin: Option<&PluginUpdate>, ended: Program) -> Option<String> {
        let updated = match ended {
            Program::Failed(why) => return Some(why),
            Program::Waits => return None,
            Program::Updated => true,
            Program::Same => false,
        };
        if let Some(plugin) = plugin
            && let Err(why) = self.plugin(plugin).await
        {
            if updated {
                self.undo().await;
            }
            return Some(why);
        }
        if updated {
            self.note().await;
        }
        None
    }

    async fn or_undo_the_plugin(&self, plugin: &PluginUpdate, ended: Program) -> Option<String> {
        let why = match ended {
            Program::Failed(why) => why,
            Program::Updated => {
                self.note().await;
                return None;
            }
            Program::Same | Program::Waits => return None,
        };
        self.undo_the_plugin(plugin).await;
        Some(why)
    }

    async fn undo_the_plugin(&self, plugin: &PluginUpdate) {
        let kind = PluginUpdateKind::Plugin;
        let undone = self.market.go_back(&plugin.id).await;
        let undone = undone.and_then(|_| self.market.decide(kind, &plugin.id, &plugin.to, None));
        if let Err(why) = undone {
            tracing::warn!(?why, "a plugin could not return to the version its program runs");
        }
        let host = crate::api::agents::current(self.api).await;
        if let Err(why) = repaired(&host, &self.program.id).await {
            tracing::warn!(why, "an AI program could not return to the version its plugin runs");
        }
    }

    fn end(&self, problem: Option<String>) {
        self.api.updating.end(&self.program.id, self.number, problem);
    }
}

enum Order {
    ProgramFirst(Option<PluginUpdate>),
    PluginDone(PluginUpdate),
}

struct Ask<'a> {
    row: &'a Row,
    program: PluginUpdate,
    order: Order,
    terms: Option<&'a str>,
}

async fn ask<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    programs: &Programs,
    asked: Ask<'_>,
) -> Result<(), Stop> {
    let Ask {
        row,
        program,
        order,
        terms,
    } = asked;
    let Some(number) = api.updating.begin(&program.id, row) else {
        return Ok(());
    };
    let before = programs.host.images.last().get(&program.id).map(|record| record.at);
    let kind = PluginUpdateKind::Program;
    let mending = program.asks.is_empty() && programs.host.images.outlived_its_plugin(&program.id);
    let started = match plugins.market.decide(kind, &program.id, &program.to, None) {
        Ok(()) if mending => Ok(()),
        Ok(()) => install::request(programs, &program.id, terms).await,
        Err(why) => Err(refused(why)),
    };
    if let Err(stop) = started {
        api.updating.end(&program.id, number, None);
        return Err(stop);
    }
    let (api, market, host) = (Arc::clone(api), plugins.market.clone(), Arc::clone(&programs.host));
    tokio::spawn(async move {
        let turn = Turn {
            api: &api,
            market: &market,
            program: &program,
            number,
            how: PluginChangeHow::Owner,
        };
        let ended = if mending {
            mended(&host, &program.id).await
        } else {
            Program::after(install::settled(&api, &program.id, before).await)
        };
        if api.updating.superseded(&program.id, number) {
            return;
        }
        let problem = match &order {
            Order::ProgramFirst(plugin) => turn.then_the_plugin(plugin.as_ref(), ended).await,
            Order::PluginDone(plugin) => turn.or_undo_the_plugin(plugin, ended).await,
        };
        turn.end(problem);
    });
    Ok(())
}

pub(super) enum Refused {
    Plugin(Refusal<Error>),
    Other(Stop),
}

impl From<Refused> for Stop {
    fn from(why: Refused) -> Self {
        match why {
            Refused::Plugin(why) => refused(why),
            Refused::Other(stop) => stop,
        }
    }
}

pub(super) async fn both<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    programs: &Programs,
    row: &Row,
    wanted: Option<&MarketplaceGet>,
) -> Result<(), Refused> {
    let terms = wanted.and_then(|wanted| wanted.terms.as_deref());
    if let Some(program) = row.program.clone() {
        let order = Order::ProgramFirst(row.plugin.clone());
        let asked = Ask {
            row,
            program,
            order,
            terms,
        };
        return ask(api, plugins, programs, asked).await.map_err(Refused::Other);
    }
    let Some(plugin) = &row.plugin else { return Ok(()) };
    let how = PluginChangeHow::Owner;
    let plain = wanted_by(plugin, how);
    let updated = plugins.market.get(&plugin.id, wanted.unwrap_or(&plain), how).await;
    updated.map_err(Refused::Plugin)?;
    let brought = brought(api, plugins, row).await.map_err(Refused::Other)?;
    let agreed =
        |program: &PluginUpdate| program.asks.is_empty() || (terms.is_some() && program.terms.as_deref() == terms);
    let Some((programs, program)) = brought.filter(|(_, program)| agreed(program)) else {
        return Ok(());
    };
    let order = Order::PluginDone(plugin.clone());
    let asked = Ask {
        row,
        program,
        order,
        terms,
    };
    ask(api, plugins, &programs, asked).await.map_err(Refused::Other)
}

async fn brought<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    row: &Row,
) -> Result<Option<(Programs, PluginUpdate)>, Stop> {
    let Some(runs) = &row.runs else { return Ok(None) };
    let connectors = plugins.market.connectors().map_err(refused)?;
    let Some(connector) = connectors.into_iter().find(|one| one.program == *runs) else {
        return Ok(None);
    };
    let programs = Programs::read(api).await;
    let part = rows::program_part(plugins, &programs, &connector)?;
    Ok(part.map(|part| (programs, part)))
}

pub(super) enum Night {
    Done,
    Waits,
    Failed,
}

async fn idle(programs: &Programs, program: &PluginUpdate) -> Program {
    if programs.host.images.outlived_its_plugin(&program.id) {
        return mended(&programs.host, &program.id).await;
    }
    match programs.host.images.update_idle(&program.id).await {
        Some(Outcome::Updated) => Program::Updated,
        Some(Outcome::WaitingForIdle) => Program::Waits,
        Some(Outcome::Unchanged) | None => Program::Same,
        Some(Outcome::Failed) => {
            let record = programs.host.images.last().remove(&program.id);
            let vendor = programs.known(&program.id).map(|known| known.recipe.vendor.clone());
            let why = record.and_then(|record| items::why(&record, vendor.as_deref().unwrap_or("the vendor")));
            Program::after(End::Failed(why))
        }
    }
}

fn night_after(problem: Option<&String>) -> Night {
    problem.map_or(Night::Done, |_| Night::Failed)
}

async fn plugin_at_night<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    row: &Row,
    plugin: &PluginUpdate,
) -> Result<Night, Stop> {
    let how = PluginChangeHow::Automatic;
    let updated = plugins.market.get(&plugin.id, &wanted_by(plugin, how), how).await;
    if let Err(why) = updated {
        tracing::warn!(plugin = plugin.id, why = said(&why), "a plugin could not update itself");
        return Ok(Night::Failed);
    }
    let brought = brought(api, plugins, row).await?;
    let Some((programs, program)) = brought else {
        return Ok(Night::Done);
    };
    let left_behind = programs.host.images.outlived_its_plugin(&program.id);
    if !program.automatic && !left_behind {
        return Ok(Night::Done);
    }
    let Some(number) = api.updating.begin(&program.id, row) else {
        return Ok(Night::Done);
    };
    let turn = Turn {
        api,
        market: &plugins.market,
        program: &program,
        number,
        how,
    };
    if !program.automatic {
        turn.undo_the_plugin(plugin).await;
        turn.end(None);
        return Ok(Night::Failed);
    }
    let problem = turn.or_undo_the_plugin(plugin, idle(&programs, &program).await).await;
    let night = night_after(problem.as_ref());
    turn.end(problem);
    Ok(night)
}

pub(super) async fn at_night<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    programs: &Programs,
    row: &Row,
) -> Result<Night, Stop> {
    let Some(program) = &row.program else {
        return match &row.plugin {
            Some(plugin) => plugin_at_night(api, plugins, row, plugin).await,
            None => Ok(Night::Waits),
        };
    };
    let Some(number) = api.updating.begin(&program.id, row) else {
        return Ok(Night::Waits);
    };
    let turn = Turn {
        api,
        market: &plugins.market,
        program,
        number,
        how: PluginChangeHow::Automatic,
    };
    let ended = idle(programs, program).await;
    let left = match ended {
        Program::Waits => Some(Night::Waits),
        Program::Same => Some(Night::Failed),
        Program::Updated | Program::Failed(_) => None,
    };
    let problem = if left.is_some() {
        None
    } else {
        turn.then_the_plugin(row.plugin.as_ref(), ended).await
    };
    let night = left.unwrap_or_else(|| night_after(problem.as_ref()));
    turn.end(problem);
    Ok(night)
}

pub(super) fn after_going_back<S: Services>(api: &Arc<Api<S>>, host: Arc<AgentHost>, row: &Row, program: String) {
    let Some(number) = api.updating.begin(&program, row) else {
        return;
    };
    let api = Arc::clone(api);
    tokio::spawn(async move {
        let problem = repaired(&host, &program).await.err();
        api.updating.end(&program, number, problem);
    });
}
