use std::sync::Arc;

use wordperch_agents::host::{Env, Hosting, PlanSource};
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::updates::HarnessPlan;
use wordperch_harness_api::Harnesses;

fn every(runtime: &AgentRuntime, env: &Env, hosting: &Hosting, harnesses: &Arc<dyn Harnesses>) -> Vec<HarnessPlan> {
    [
        super::claude::plan(runtime, env, hosting, Arc::clone(harnesses)),
        super::codex::plan(runtime, env, hosting),
        super::opencode::plan(runtime, env, &hosting.recipes),
    ]
    .into_iter()
    .chain(
        harnesses
            .supplied()
            .iter()
            .map(|supplied| super::plugged::plan(runtime, env, &hosting.recipes, supplied)),
    )
    .flatten()
    .collect()
}

pub fn source(harnesses: Arc<dyn Harnesses>) -> PlanSource {
    Arc::new(move |runtime, env, hosting| every(runtime, env, hosting, &harnesses))
}
