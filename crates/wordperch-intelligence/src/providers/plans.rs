//! Every agent program's image plan, in the order the runtime lists them (Kotlin `AgentImages.builtInPlans`):
//! Claude, Codex, then OpenCode. A program whose plan can't be made is left out, as Kotlin's `mapNotNull` does.

use wordperch_agents::host::{Env, Hosting, PlanSource};
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::updates::HarnessPlan;

/// The built-in plans: each program waits with its reason until the owner placed its files.
pub fn built_in(runtime: &AgentRuntime, env: &Env, hosting: &Hosting) -> Vec<HarnessPlan> {
    [
        super::claude::plan(runtime, env, hosting),
        super::codex::plan(runtime, env, hosting),
        super::opencode::plan(runtime, env),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// [`built_in`] as the agent host takes it.
pub fn source() -> PlanSource {
    std::sync::Arc::new(built_in)
}
