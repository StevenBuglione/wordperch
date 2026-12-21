use wordperch_agents::host::{Env, Hosting, PlanSource};
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::updates::HarnessPlan;

pub fn built_in(runtime: &AgentRuntime, env: &Env, hosting: &Hosting) -> Vec<HarnessPlan> {
    [
        super::claude::plan(runtime, env, hosting),
        super::codex::plan(runtime, env, hosting),
        super::opencode::plan(runtime, env, &hosting.recipes),
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub fn source() -> PlanSource {
    std::sync::Arc::new(built_in)
}
