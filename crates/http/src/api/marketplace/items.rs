use std::sync::Arc;

use wordperch_agents::host::AgentHost;
use wordperch_agents::updates::{Outcome, UpdateRecord};
use wordperch_contract::types::{
    AgentRecipe, AgentRuntimeStatus, HarnessInstall, HarnessInstallPhase, HarnessReadiness, Marketplace,
    MarketplaceItem, MarketplaceProgram, MarketplaceProgress, MarketplaceState, MarketplaceStep, MarketplaceStepName,
    MarketplaceStepState,
};
use wordperch_plugins_api::market::{Market as _, Offer, Setup, SetupState};

use super::Plugins;
use super::refused;
use super::updates::rows::underway;
use crate::Services;
use crate::api::Api;
use crate::api::account::Stop;

const UNREADY: &str = "Its program has to be prepared again before it can answer.";
pub(super) const NO_SANDBOX: &str = "This server can't run AI programs yet. Its sandbox isn't available.";
const STEPS: [MarketplaceStepName; 5] = [
    MarketplaceStepName::Plugin,
    MarketplaceStepName::Download,
    MarketplaceStepName::Prepare,
    MarketplaceStepName::Check,
    MarketplaceStepName::SignIn,
];

#[derive(Debug)]
pub(super) struct Programs {
    pub(super) host: Arc<AgentHost>,
    view: AgentRuntimeStatus,
}

pub(super) struct Known<'a> {
    pub(super) recipe: &'a AgentRecipe,
    pub(super) harness: Option<&'a HarnessReadiness>,
    pub(super) provider: String,
}

impl Known<'_> {
    pub(super) fn installed(&self) -> bool {
        self.harness.is_some_and(|harness| harness.image.is_some())
    }

    pub(super) fn accepted(&self) -> bool {
        self.recipe.approved
    }

    pub(super) fn version(&self) -> Option<String> {
        let harness = self.harness?;
        let image = harness.image.as_ref()?;
        image.version.clone().or_else(|| harness.installed.clone())
    }

    pub(super) fn updatable(&self) -> bool {
        self.installed() && !self.current()
    }

    fn sound(&self) -> bool {
        let image = self.harness.and_then(|harness| harness.image.as_ref());
        image.is_some_and(|image| image.verified)
    }

    fn current(&self) -> bool {
        self.sound() && self.version().as_deref() == Some(self.recipe.version.as_str())
    }
}

impl Programs {
    pub(super) async fn read<S: Services>(api: &Arc<Api<S>>) -> Self {
        let host = crate::api::agents::current(api).await;
        let view = host.view().await;
        Self { host, view }
    }

    pub(super) const fn sandboxed(&self) -> bool {
        self.view.engine.is_some()
    }

    pub(super) fn known(&self, program: &str) -> Option<Known<'_>> {
        let recipes = self.view.recipes.as_ref()?;
        let recipe = recipes.programs.iter().find(|recipe| recipe.id == program)?;
        Some(Known {
            recipe,
            harness: self.view.harnesses.iter().find(|harness| harness.id == program),
            provider: self.host.recipes.program(program)?.provider.to_string(),
        })
    }

    pub(super) fn ready(&self, program: &str) -> bool {
        self.known(program).is_some_and(|known| {
            let idle = known.harness.is_some_and(|harness| harness.installing.is_none());
            idle && known.current()
        })
    }

    pub(super) fn left_behind(&self, program: &str) -> bool {
        self.known(program)
            .is_some_and(|known| known.installed() && !known.sound())
    }

    pub(super) fn placed_by_owner(&self, program: &str) -> bool {
        self.host.images.installable(program) && self.known(program).is_some_and(|known| !known.accepted())
    }
}

fn progress(at: usize, now: MarketplaceStepState) -> MarketplaceProgress {
    let steps = STEPS
        .iter()
        .enumerate()
        .map(|(place, &step)| MarketplaceStep {
            step,
            state: match place.cmp(&at) {
                std::cmp::Ordering::Less => MarketplaceStepState::Done,
                std::cmp::Ordering::Equal => now,
                std::cmp::Ordering::Greater => MarketplaceStepState::Waiting,
            },
        })
        .collect();
    MarketplaceProgress {
        steps,
        received: None,
        total: None,
        problem: None,
    }
}

pub(super) fn installing(install: Option<&HarnessInstall>) -> MarketplaceProgress {
    let Some(install) = install else {
        return progress(1, MarketplaceStepState::Now);
    };
    let at = match install.phase {
        HarnessInstallPhase::Waiting | HarnessInstallPhase::Downloading => 1,
        HarnessInstallPhase::Building => 2,
        HarnessInstallPhase::Checking => 3,
    };
    MarketplaceProgress {
        received: install.received,
        total: install.total,
        ..progress(at, MarketplaceStepState::Now)
    }
}

pub(super) fn finishing() -> MarketplaceProgress {
    progress(3, MarketplaceStepState::Now)
}

pub(super) fn stopped(problem: Option<String>) -> MarketplaceProgress {
    MarketplaceProgress {
        problem,
        ..progress(1, MarketplaceStepState::Stopped)
    }
}

pub(super) fn why(record: &UpdateRecord, vendor: &str) -> Option<String> {
    if record.outcome != Outcome::Failed {
        return None;
    }
    let first = record.reasons.first().map_or("", String::as_str);
    Some(if first.starts_with("The program could not be fetched") {
        format!("The download from {vendor} didn't finish. Check this server's internet connection, then try again.")
    } else if first.starts_with("The image could not be built") {
        "The program couldn't be prepared on this server. Try again, and check that the disk isn't full.".to_owned()
    } else {
        "The program didn't pass WordPerch's check, so it wasn't turned on.".to_owned()
    })
}

fn overlay<S: Services>(
    api: &Api<S>,
    item: &mut MarketplaceItem,
    program: &str,
    programs: &Programs,
    setup: Option<&Setup>,
) {
    let Some(known) = programs.known(program) else {
        return;
    };
    let recipe = known.recipe;
    item.program = Some(MarketplaceProgram {
        id: recipe.id.clone(),
        name: recipe.name.clone(),
        vendor: recipe.vendor.clone(),
        terms: recipe.terms.clone(),
        accepted: known.accepted(),
        provider: known.provider.clone(),
        version: recipe.version.clone(),
        installed: known.version(),
    });
    if item.state == MarketplaceState::Get {
        let blocker = if programs.sandboxed() {
            recipe.unavailable.clone()
        } else {
            Some(NO_SANDBOX.to_owned())
        };
        if blocker.is_some() {
            item.state = MarketplaceState::Unavailable;
            item.problem = blocker;
        }
        return;
    }
    if !matches!(item.state, MarketplaceState::Installed | MarketplaceState::Update) {
        return;
    }
    if let Some((_, progress)) = underway(api, programs, program) {
        item.state = MarketplaceState::Installing;
        item.progress = Some(progress);
        return;
    }
    let phase = known.harness.and_then(|harness| harness.installing.as_ref());
    let running = setup.is_some_and(|setup| setup.state == SetupState::Running);
    if running || (phase.is_some() && !known.sound()) {
        item.state = MarketplaceState::Installing;
        item.progress = Some(installing(phase));
    } else if !programs.sandboxed() {
        item.state = MarketplaceState::Failed;
        item.problem = Some(NO_SANDBOX.to_owned());
    } else if !known.installed() {
        let problem = setup.and_then(|setup| setup.problem.clone());
        item.state = MarketplaceState::Stopped;
        item.progress = Some(stopped(problem));
    } else if !known.sound() {
        let problem = setup.and_then(|setup| setup.problem.clone());
        let problem = problem.or_else(|| api.updating.last_problem(program));
        item.state = MarketplaceState::Stopped;
        item.progress = Some(stopped(problem.or_else(|| Some(UNREADY.to_owned()))));
    } else if item.state == MarketplaceState::Update && item.problem.is_none() {
        item.problem = api.updating.problem(program, &item.version);
    }
}

pub(super) async fn list<S: Services>(api: &Arc<Api<S>>, plugins: &Plugins<S>) -> Result<Marketplace, Stop> {
    let found = plugins.market.offers().await.map_err(refused)?;
    let setups = plugins.market.setups().map_err(refused)?;
    let programs = Programs::read(api).await;
    let items = found
        .offers
        .into_iter()
        .map(|offer| shown(api, offer, &programs, &setups))
        .collect();
    Ok(Marketplace {
        items,
        unread: found.unread,
    })
}

fn shown<S: Services>(api: &Api<S>, offer: Offer, programs: &Programs, setups: &[Setup]) -> MarketplaceItem {
    let Offer { mut item, program } = offer;
    if let Some(program) = program {
        let setup = setups.iter().find(|setup| setup.plugin == item.id);
        overlay(api, &mut item, &program, programs, setup);
    } else if item.program.is_some() && item.state == MarketplaceState::Get && !programs.sandboxed() {
        (item.state, item.problem) = (MarketplaceState::Unavailable, Some(NO_SANDBOX.to_owned()));
    }
    item
}

pub(super) async fn offer<S: Services>(
    plugins: &Plugins<S>,
    id: &str,
    registry: Option<&str>,
) -> Result<Option<Offer>, Stop> {
    let found = plugins.market.offers().await.map_err(refused)?.offers;
    let mut matching = found.into_iter().filter(|offer| offer.item.id == id);
    Ok(match registry {
        Some(registry) => matching.find(|offer| offer.item.registry.as_deref() == Some(registry)),
        None => matching.next(),
    })
}

pub(super) async fn one<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    id: &str,
) -> Result<MarketplaceItem, Stop> {
    let offer = offer(plugins, id, None).await?.ok_or_else(super::not_found)?;
    let setups = plugins.market.setups().map_err(refused)?;
    let programs = Programs::read(api).await;
    Ok(shown(api, offer, &programs, &setups))
}
