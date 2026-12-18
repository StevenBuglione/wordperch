//! Where a provider's containers run (the parts of Kotlin's `AgentHost` a provider uses: `AgentClaude`,
//! `CodexContainers`, `OpenCodeContainers`): the runtime that names readers' volumes with the server's key, the
//! image of each program verified just before use, each provider's egress proxy, the volume helper, and the
//! owner's ledger of runs. There is no other way to run a program: without an engine every step is refused with
//! the reason, and nothing falls back to a host process.

use std::sync::Arc;

use wordperch_agents::Error;
use wordperch_agents::host::{AgentHost, NO_ENGINE, ProxyFn};
use wordperch_agents::images::ImageFacts;
use wordperch_agents::runs::AgentRuns;
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::supervisor::{BoxFuture, ImageFn};

/// The image of a program, verified just before use.
pub type VerifiedFn = Arc<dyn Fn(String) -> BoxFuture<Result<ImageFacts, Error>> + Send + Sync>;

/// What a provider runs its containers with.
#[derive(Clone)]
pub struct Hosting {
    /// `None` when no rootless engine is ready.
    pub runtime: Option<AgentRuntime>,
    pub verified: VerifiedFn,
    pub proxy: ProxyFn,
    pub prepare: ImageFn,
    pub runs: Arc<AgentRuns>,
}

impl std::fmt::Debug for Hosting {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Hosting")
    }
}

impl Hosting {
    /// The server's agent host.
    pub fn of(host: &Arc<AgentHost>) -> Self {
        let images = Arc::clone(host);
        let egress = Arc::clone(host);
        Self {
            runtime: host.runtime.clone(),
            verified: Arc::new(move |program: String| {
                let host = Arc::clone(&images);
                Box::pin(async move { host.images.verified(&program).await })
            }),
            proxy: Arc::new(move |provider: String| {
                let host = Arc::clone(&egress);
                Box::pin(async move { host.egress.url(&provider).await })
            }),
            prepare: Arc::clone(&host.prepare),
            runs: Arc::clone(&host.runs),
        }
    }

    /// No agent host: every step is refused with [`NO_ENGINE`], and nothing runs.
    pub fn unavailable() -> Self {
        Self {
            runtime: None,
            verified: Arc::new(|_| Box::pin(async { Err(Error::refused(NO_ENGINE)) })),
            proxy: Arc::new(|_| Box::pin(async { Err(Error::refused(NO_ENGINE)) })),
            prepare: Arc::new(|| Box::pin(async { Err(Error::refused(NO_ENGINE)) })),
            runs: Arc::new(AgentRuns::default()),
        }
    }

    /// The runtime, or the refusal every step without an engine gets.
    pub fn runtime(&self) -> Result<&AgentRuntime, Error> {
        self.runtime.as_ref().ok_or_else(|| Error::refused(NO_ENGINE))
    }

    pub async fn verified(&self, program: &str) -> Result<ImageFacts, Error> {
        (self.verified)(program.to_owned()).await
    }

    pub async fn proxy(&self, provider: &str) -> Result<String, Error> {
        (self.proxy)(provider.to_owned()).await
    }

    pub async fn prepare(&self) -> Result<String, Error> {
        (self.prepare)().await
    }
}
