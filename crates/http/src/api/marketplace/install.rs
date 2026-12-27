use std::sync::Arc;
use std::time::{Duration, SystemTime};

use wordperch_agents::updates::Outcome;
use wordperch_contract::types::{
    AgentDownloadApproval, MarketplaceGet, MarketplaceItem, MarketplaceProgram, PluginChangeHow, PluginUpdateKind,
};
use wordperch_core::language::Language;
use wordperch_intelligence_api::settings::{Change, OpenCodeChange, SettingsCalls as _};
use wordperch_library_api::inbox::told::Told;
use wordperch_plugins_api::market::{Market as _, Setup, SetupState};
use wordperch_store::now;

use super::items::{self, Known, Programs};
use super::updates::{self, rows::Row};
use super::why::{Why, no_sandbox};
use super::{Plugins, conflict, not_found, refused};
use crate::api::Api;
use crate::api::account::Stop;
use crate::{Ports, Services};

const LOOK_EVERY: Duration = Duration::from_millis(500);
const LOOKS_WITHOUT_NEWS: u32 = 20;

pub(super) async fn get<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    id: &str,
    wanted: &MarketplaceGet,
    reader: Option<String>,
    language: Language,
) -> Result<MarketplaceItem, Stop> {
    let offer = items::offer(plugins, id, wanted.registry.as_deref(), Language::English)
        .await?
        .ok_or_else(not_found)?;
    let fresh = offer.item.installed.is_none();
    let programs = Programs::read(api).await;
    if let Some(program) = &offer.program {
        possible(&programs, program, wanted)?;
    } else if let Some(brought) = &offer.item.program {
        brings(&programs, brought, wanted)?;
    }
    let runs = |program: &String| programs.known(program).is_some_and(|known| known.installed());
    if !fresh
        && offer.program.as_ref().is_some_and(runs)
        && let Some(row) = updates::of_plugin(api, plugins, &programs, id).await?
    {
        let asked = (PluginUpdateKind::Plugin, id, &allowing(wanted, &row));
        updates::this(api, plugins, &programs, &row, asked).await?;
        return items::one(api, plugins, id, language).await;
    }
    let in_place = offer.item.installed.as_deref() == Some(wanted.version.as_str());
    if !in_place
        || !offer
            .program
            .as_ref()
            .is_some_and(|program| programs.left_behind(program))
    {
        let owner = PluginChangeHow::Owner;
        plugins.market.get(id, wanted, owner).await.map_err(refused)?;
    }
    if let Some(program) = connector_of(plugins, id)?.or(offer.program) {
        let programs = if fresh { Programs::read(api).await } else { programs };
        let order = Order {
            plugin: id,
            program: &program,
            terms: wanted.terms.as_deref(),
            reader,
            fresh,
        };
        begin(api, plugins, &programs, order).await?;
    }
    items::one(api, plugins, id, language).await
}

fn allowing(wanted: &MarketplaceGet, row: &Row) -> MarketplaceGet {
    let more = row.plugin.as_ref().is_some_and(|plugin| !plugin.asks.is_empty());
    MarketplaceGet {
        allow: wanted.allow || !more,
        ..wanted.clone()
    }
}

fn connector_of<S: Services>(plugins: &Plugins<S>, id: &str) -> Result<Option<String>, Stop> {
    let connected = plugins.market.connectors().map_err(refused)?;
    let connected = connected.into_iter().find(|connector| connector.plugin == id);
    Ok(connected.map(|connector| connector.program))
}

pub(in crate::api) async fn connect<S: Services>(
    api: &Arc<Api<S>>,
    program: &str,
    reader: Option<String>,
) -> Result<(), Stop> {
    let Some(plugins) = api.running_plugins().await else {
        return Ok(());
    };
    let connected = plugins.market.connectors().map_err(refused)?;
    if connected.iter().any(|connector| connector.program == program) {
        return Ok(());
    }
    let offers = plugins.market.offers(Language::English).await.map_err(refused)?.offers;
    let offer = offers
        .into_iter()
        .find(|offer| offer.program.as_deref() == Some(program) && offer.item.installed.is_none());
    let Some(item) = offer.map(|offer| offer.item) else {
        return Ok(());
    };
    let wanted = MarketplaceGet {
        receipt: None,
        version: item.version,
        permissions: item.permissions,
        registry: item.registry,
        terms: None,
        allow: false,
    };
    let owner = PluginChangeHow::Owner;
    plugins.market.get(&item.id, &wanted, owner).await.map_err(refused)?;
    let provider = wordperch_agents::recipes::programs::provider_of(program);
    switch_on(api, provider, reader.as_deref()).await
}

fn brings(programs: &Programs, brought: &MarketplaceProgram, wanted: &MarketplaceGet) -> Result<(), Stop> {
    if !programs.sandboxed() {
        return Err(conflict("sandbox_unavailable", no_sandbox(Language::English)));
    }
    if wanted.terms.as_deref() == Some(brought.terms.as_str()) {
        return Ok(());
    }
    Err(unread(&brought.vendor))
}

fn unread(vendor: &str) -> Stop {
    conflict("terms_needed", &format!("Read and accept {vendor}'s terms first."))
}

fn possible(programs: &Programs, program: &str, wanted: &MarketplaceGet) -> Result<(), Stop> {
    let known = programs.known(program).ok_or_else(not_found)?;
    if !programs.sandboxed() {
        return Err(conflict("sandbox_unavailable", no_sandbox(Language::English)));
    }
    if let Some(why) = &known.recipe.unavailable {
        return Err(conflict("program_unavailable", why));
    }
    agreed(programs, &known, wanted.terms.as_deref())
}

pub(super) fn agreed(programs: &Programs, known: &Known<'_>, terms: Option<&str>) -> Result<(), Stop> {
    let recipe = known.recipe;
    if recipe.approved || terms == Some(recipe.terms.as_str()) {
        return Ok(());
    }
    if terms.is_none() && programs.placed_by_owner(&recipe.id) {
        return Ok(());
    }
    Err(unread(&recipe.vendor))
}

pub(super) async fn request(programs: &Programs, program: &str, terms: Option<&str>) -> Result<(), Stop> {
    let known = programs.known(program).ok_or_else(not_found)?;
    let recipe = known.recipe;
    if !recipe.approved && terms == Some(recipe.terms.as_str()) {
        let approval = AgentDownloadApproval {
            approved: true,
            terms: recipe.terms.clone(),
        };
        let approved = programs.host.approve_download(program, &approval).await;
        return approved
            .map(drop)
            .map_err(|refusal| conflict("terms_needed", &refusal.0));
    }
    programs.host.images.request(program);
    Ok(())
}

struct Order<'a> {
    plugin: &'a str,
    program: &'a str,
    terms: Option<&'a str>,
    reader: Option<String>,
    fresh: bool,
}

async fn begin<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    programs: &Programs,
    order: Order<'_>,
) -> Result<(), Stop> {
    let Order {
        plugin,
        program,
        terms,
        reader,
        fresh,
    } = order;
    let Some(known) = programs.known(program) else {
        return Ok(());
    };
    if !programs.sandboxed() {
        return Err(conflict("sandbox_unavailable", no_sandbox(Language::English)));
    }
    agreed(programs, &known, terms)?;
    if fresh {
        switch_on(api, &known.provider, reader.as_deref()).await?;
    }
    let mut setup = Setup {
        plugin: plugin.to_owned(),
        program: program.to_owned(),
        asked_by: reader,
        state: SetupState::Ready,
        problem: None,
    };
    if programs.ready(program) {
        return plugins.market.save_setup(&setup).map_err(refused);
    }
    let before = programs.host.images.last().get(program).map(|record| record.at);
    setup.state = SetupState::Running;
    plugins.market.save_setup(&setup).map_err(refused)?;
    request(programs, program, terms).await?;
    follow(api, setup, before);
    Ok(())
}

async fn switch_on<S: Services>(api: &Arc<Api<S>>, provider: &str, reader: Option<&str>) -> Result<(), Stop> {
    let mut change = Change::default();
    match provider {
        "claude" => change.claude_readers = Some(true),
        "codex" if reader.is_some() => change.codex_operator = Some(true),
        "openrouter" if api.config.ai.providers.openrouter.is_none() => {
            change.reader_open_code = Some(OpenCodeChange {
                on: Some(true),
                ..OpenCodeChange::default()
            });
        }
        _ => return Ok(()),
    }
    let reader = reader.map(str::to_owned);
    api.db(move |store| store.write(|tx| S::AiSettings::write::<Ports<S>>(tx, &change, reader.as_deref(), now())))
        .await?;
    Ok(())
}

pub(in crate::api) async fn claim<S: Services>(api: &Arc<Api<S>>, reader: &str) -> Result<(), Stop> {
    let Some(market) = api.plugin_market().await else {
        return Ok(());
    };
    let asked = market.setups().map_err(refused)?;
    if !asked.iter().any(|setup| setup.program == "codex") {
        return Ok(());
    }
    let unclaimed = api
        .db(|store| store.read(S::AiSettings::codex_operator))
        .await?
        .is_none();
    if unclaimed {
        switch_on(api, "codex", Some(reader)).await?;
    }
    Ok(())
}

pub(super) enum End {
    Done(Outcome),
    Failed(Option<Why>),
    Lost,
}

pub(super) async fn settled<S: Services>(api: &Arc<Api<S>>, program: &str, before: Option<SystemTime>) -> End {
    let mut quiet = 0;
    loop {
        tokio::time::sleep(LOOK_EVERY).await;
        let host = crate::api::agents::current(api).await;
        let record = host.images.last().remove(program);
        let fresh = record.filter(|record| Some(record.at) != before && record.outcome != Outcome::WaitingForIdle);
        if let Some(record) = fresh {
            let vendor = host.recipes.program(program).map(|known| known.vendor.to_string());
            return match record.outcome {
                Outcome::Failed => {
                    tracing::warn!(program, reasons = ?record.reasons, "an AI program could not be installed");
                    End::Failed(Why::of(&record, vendor))
                }
                outcome @ (Outcome::Updated | Outcome::Unchanged | Outcome::WaitingForIdle) => End::Done(outcome),
            };
        }
        let waits = host
            .images
            .last()
            .get(program)
            .is_some_and(|record| record.outcome == Outcome::WaitingForIdle);
        if waits || host.images.installing().contains_key(program) {
            quiet = 0;
        } else {
            quiet += 1;
        }
        if quiet > LOOKS_WITHOUT_NEWS {
            return End::Lost;
        }
    }
}

fn follow<S: Services>(api: &Arc<Api<S>>, setup: Setup, before: Option<SystemTime>) {
    let api = Arc::clone(api);
    tokio::spawn(async move {
        let end = settled(&api, &setup.program, before).await;
        let Some(market) = api.plugin_market().await else {
            return;
        };
        let current = market.setups().unwrap_or_default();
        let running = |known: &Setup| known.plugin == setup.plugin && known.state == SetupState::Running;
        if !current.iter().any(running) {
            return;
        }
        let problem = match end {
            End::Done(_) => None,
            End::Failed(why) => Some(why.unwrap_or(Why::Interrupted)),
            End::Lost => Some(Why::Interrupted),
        };
        let ready = problem.is_none();
        let finished = Setup {
            state: if ready { SetupState::Ready } else { SetupState::Stopped },
            problem: problem.as_ref().and_then(Why::kept),
            ..setup
        };
        if let Err(why) = market.save_setup(&finished) {
            tracing::warn!(?why, "an AI program's install could not be recorded");
        }
        if ready {
            tell(&api, &market, &finished).await;
        }
    });
}

async fn tell<S: Services>(api: &Arc<Api<S>>, market: &S::PluginMarket, setup: &Setup) {
    let Some(reader) = &setup.asked_by else { return };
    let connectors = market.connectors().unwrap_or_default();
    let Some(connector) = connectors.into_iter().find(|one| one.plugin == setup.plugin) else {
        return;
    };
    let ready = Told::PluginReady { name: connector.name };
    if crate::api::push::tell_reader(api, reader, "plugin_ready", ready)
        .await
        .is_err()
    {
        tracing::warn!("the owner could not be told that an AI is ready");
    }
}

pub(super) async fn cancel<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    id: &str,
    language: Language,
) -> Result<MarketplaceItem, Stop> {
    let setups = plugins.market.setups().map_err(refused)?;
    let running = setups
        .into_iter()
        .find(|setup| setup.plugin == id && setup.state == SetupState::Running);
    let updating = connector_of(plugins, id)?.filter(|program| api.updating.cancel(program));
    if let Some(program) = updating {
        Programs::read(api).await.host.images.cancel(&program);
    } else if let Some(setup) = running {
        let program = setup.program.clone();
        plugins
            .market
            .save_setup(&Setup {
                state: SetupState::Stopped,
                problem: None,
                ..setup
            })
            .map_err(refused)?;
        stop(&Programs::read(api).await, &program).await?;
    }
    items::one(api, plugins, id, language).await
}

pub(super) async fn stop(programs: &Programs, program: &str) -> Result<(), Stop> {
    let installed = programs.known(program).is_some_and(|known| known.installed());
    if installed || programs.placed_by_owner(program) {
        programs.host.images.cancel(program);
        return Ok(());
    }
    withdraw(programs, program).await
}

pub(super) async fn withdraw(programs: &Programs, program: &str) -> Result<(), Stop> {
    let withdrawn = AgentDownloadApproval {
        approved: false,
        terms: String::new(),
    };
    let done = programs.host.approve_download(program, &withdrawn).await;
    done.map(drop).map_err(|refusal| conflict("terms_kept", &refusal.0))
}

pub(super) fn resume<S: Services>(api: &Arc<Api<S>>) {
    let api = Arc::clone(api);
    tokio::spawn(async move {
        let Some(market) = api.plugin_market().await else {
            return;
        };
        let interrupted: Vec<Setup> = market
            .setups()
            .unwrap_or_default()
            .into_iter()
            .filter(|setup| setup.state == SetupState::Running)
            .collect();
        for setup in interrupted {
            let programs = Programs::read(&api).await;
            let before = programs.host.images.last().get(&setup.program).map(|record| record.at);
            if request(&programs, &setup.program, None).await.is_ok() {
                follow(&api, setup, before);
            }
        }
    });
}
