use std::sync::Arc;

use wordperch_agents::Error;
use wordperch_agents::host::{AgentHost, NO_ENGINE, ProxyFn};
use wordperch_agents::images::ImageFacts;
use wordperch_agents::runs::AgentRuns;
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::supervisor::{BoxFuture, ImageFn};
use wordperch_intelligence_api::providers::turns::{Opened, ToolFn, Turn, Turns};

use super::desk::Desk;
use wordperch_harness_api::{Fault, Harnesses, Loaded, Pending};

pub type VerifiedFn = Arc<dyn Fn(String) -> BoxFuture<Result<ImageFacts, Error>> + Send + Sync>;

#[derive(Clone)]
pub struct Hosting {
    pub runtime: Option<AgentRuntime>,
    pub verified: VerifiedFn,
    pub proxy: ProxyFn,
    pub prepare: ImageFn,
    pub runs: Arc<AgentRuns>,
    pub harnesses: Arc<dyn Harnesses>,
    pub desk: Desk,
}

#[derive(Debug)]
struct NoHarness;

impl Harnesses for NoHarness {
    fn find<'a>(&'a self, _program: &'a str) -> Pending<'a, Arc<Loaded>> {
        Box::pin(async { Err(Fault::Unloaded) })
    }
}

struct NoTurns;

impl Turns for NoTurns {
    fn open(&self, _turn: Turn, _used: ToolFn) -> Opened {
        Opened::default()
    }

    fn renew(&self, _: &str) {}

    fn close(&self, _token: &str) {}

    fn answer(&self, _authorization: String, _body: String) -> BoxFuture<(u16, String)> {
        Box::pin(async { (503, String::new()) })
    }
}

impl std::fmt::Debug for Hosting {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Hosting")
    }
}

impl Hosting {
    pub fn of(host: &Arc<AgentHost>, harnesses: Arc<dyn Harnesses>, turns: Arc<dyn Turns>) -> Self {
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
            harnesses,
            desk: Desk::new(host.runtime.clone(), turns),
        }
    }

    pub fn unavailable() -> Self {
        Self {
            runtime: None,
            verified: Arc::new(|_| Box::pin(async { Err(Error::refused(NO_ENGINE)) })),
            proxy: Arc::new(|_| Box::pin(async { Err(Error::refused(NO_ENGINE)) })),
            prepare: Arc::new(|| Box::pin(async { Err(Error::refused(NO_ENGINE)) })),
            runs: Arc::new(AgentRuns::default()),
            harnesses: Arc::new(NoHarness),
            desk: Desk::new(None, Arc::new(NoTurns)),
        }
    }

    pub fn runtime(&self) -> Result<&AgentRuntime, Error> {
        self.runtime.as_ref().ok_or_else(|| Error::refused(NO_ENGINE))
    }

    pub async fn verified(&self, program: &str) -> Result<ImageFacts, Error> {
        (self.verified)(program.to_owned()).await
    }

    pub async fn harness(&self, program: &str) -> Result<Arc<Loaded>, Error> {
        let found = self.harnesses.find(program).await;
        found.map_err(|fault| Error::refused(fault.to_string()))
    }

    pub async fn proxy(&self, provider: &str) -> Result<String, Error> {
        (self.proxy)(provider.to_owned()).await
    }

    pub async fn prepare(&self) -> Result<String, Error> {
        (self.prepare)().await
    }
}
