//! The server's egress proxies, one per provider (Kotlin `EgressSupervisor`, #176). A proxy starts the first time a
//! provider's agent needs one ([`EgressSupervisor::url`]); from then on [`EgressSupervisor::check`] looks at each
//! proxy every 30 seconds: one that stopped, left its two networks or whose policy changed is replaced. A failed
//! start is retried after a growing pause, up to five minutes. A provider without a policy gets no proxy, so its
//! agents have no way out. The owner sees counts and refusals (method, host, port, reason), never content.

use std::collections::{BTreeMap, VecDeque};
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use crate::Error;
use crate::egress::{self, EgressEvent, EgressPolicy, EgressProxy, PORT};
use crate::runtime::AgentRuntime;

/// One request the proxy refused, as the owner sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EgressRefusal {
    pub time: Option<String>,
    pub method: Option<String>,
    pub host: Option<String>,
    pub port: Option<String>,
    pub reason: Option<String>,
}

/// `Stopped`: no agent has needed it yet. `Restarting`: it stopped and the server is starting it again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EgressStatus {
    Stopped,
    Running,
    Restarting,
    Failed,
}

/// One provider's proxy as the owner sees it (Kotlin `EgressState`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EgressState {
    pub provider: String,
    pub status: EgressStatus,
    pub hosts: Vec<String>,
    pub open_web: bool,
    /// When the running proxy started, or when the last start failed.
    pub since: Option<SystemTime>,
    pub restarts: i64,
    pub problem: Option<String>,
    pub admitted: i64,
    pub refused: i64,
    /// Most recent first.
    pub refusals: Vec<EgressRefusal>,
}

impl EgressState {
    /// A provider whose proxy no agent has asked for.
    pub fn stopped(provider: &str, planned: Option<&EgressPolicy>) -> Self {
        Self {
            provider: provider.to_owned(),
            status: EgressStatus::Stopped,
            hosts: planned.map_or_default(|p| p.hosts.clone()),
            open_web: planned.is_some_and(|p| p.open_web),
            since: None,
            restarts: 0,
            problem: None,
            admitted: 0,
            refused: 0,
            refusals: Vec::new(),
        }
    }
}

pub type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;
/// Builds (or returns the built) proxy image.
pub type ImageFn = Arc<dyn Fn() -> BoxFuture<Result<String, Error>> + Send + Sync>;
/// The policy for one provider: its declared hosts and the owner's open web choice, or none.
pub type PolicyFn = Arc<dyn Fn(&str) -> Option<EgressPolicy> + Send + Sync>;
pub type Clock = Arc<dyn Fn() -> SystemTime + Send + Sync>;

#[derive(Default)]
struct Counters {
    admitted: AtomicI64,
    refused: AtomicI64,
    refusals: Mutex<VecDeque<EgressRefusal>>,
}

struct Slot {
    proxy: Option<EgressProxy>,
    policy: Option<EgressPolicy>,
    status: EgressStatus,
    since: Option<SystemTime>,
    restarts: i64,
    failures: u32,
    problem: Option<String>,
    retry_at: Option<SystemTime>,
}

struct Entry {
    slot: tokio::sync::Mutex<Slot>,
    counters: Arc<Counters>,
}

pub struct EgressSupervisor {
    runtime: AgentRuntime,
    image: ImageFn,
    policy: PolicyFn,
    clock: Clock,
    pub keep: usize,
    slots: Mutex<BTreeMap<String, Arc<Entry>>>,
    closed: AtomicBool,
    health: Mutex<Option<tokio::task::JoinHandle<()>>>,
}

impl std::fmt::Debug for EgressSupervisor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("EgressSupervisor")
    }
}

/// The pause after `failures` failed starts: 1, 2, 4 … seconds, at most five minutes.
pub fn pause(failures: u32) -> Duration {
    Duration::from_secs(300u64.min(1u64 << failures.saturating_sub(1).min(9)))
}

impl EgressSupervisor {
    pub fn new(runtime: AgentRuntime, image: ImageFn, policy: PolicyFn, clock: Clock) -> Self {
        Self {
            runtime,
            image,
            policy,
            clock,
            keep: 20,
            slots: Mutex::new(BTreeMap::new()),
            closed: AtomicBool::new(false),
            health: Mutex::new(None),
        }
    }

    fn entry(&self, provider: &str) -> Arc<Entry> {
        let mut slots = self.slots.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        Arc::clone(slots.entry(provider.to_owned()).or_insert_with(|| {
            Arc::new(Entry {
                slot: tokio::sync::Mutex::new(Slot {
                    proxy: None,
                    policy: None,
                    status: EgressStatus::Stopped,
                    since: None,
                    restarts: 0,
                    failures: 0,
                    problem: None,
                    retry_at: None,
                }),
                counters: Arc::new(Counters::default()),
            })
        }))
    }

    /// The proxy's address for `provider`'s agents. Starts the proxy, or replaces one that is not healthy.
    pub async fn url(&self, provider: &str) -> Result<String, Error> {
        let entry = self.entry(provider);
        let mut slot = entry.slot.lock().await;
        self.ensure(provider, &mut slot, &entry.counters, false).await?;
        match &slot.proxy {
            Some(proxy) => Ok(proxy.url.clone()),
            None => Err(Error::refused(
                slot.problem
                    .clone()
                    .unwrap_or_else(|| "The egress proxy is not running".into()),
            )),
        }
    }

    /// Looks at every proxy started so far and replaces any that stopped, left its networks or changed policy.
    pub async fn check(&self) {
        let entries: Vec<(String, Arc<Entry>)> = {
            let slots = self.slots.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            slots.iter().map(|(k, v)| (k.clone(), Arc::clone(v))).collect()
        };
        for (provider, entry) in entries {
            let mut slot = entry.slot.lock().await;
            let _ = self.ensure(&provider, &mut slot, &entry.counters, true).await;
        }
    }

    /// Every provider whose proxy has been asked for, plus any in `known` that has not, as stopped.
    pub async fn states(&self, known: &[String]) -> Vec<EgressState> {
        let mut providers: Vec<String> = known.to_vec();
        let started: Vec<(String, Arc<Entry>)> = {
            let slots = self.slots.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            slots.iter().map(|(k, v)| (k.clone(), Arc::clone(v))).collect()
        };
        for (provider, _) in &started {
            if !providers.contains(provider) {
                providers.push(provider.clone());
            }
        }
        let mut states = Vec::new();
        for provider in providers {
            let Some((_, entry)) = started.iter().find(|(p, _)| *p == provider) else {
                states.push(EgressState::stopped(&provider, (self.policy)(&provider).as_ref()));
                continue;
            };
            let slot = entry.slot.lock().await;
            let planned = slot.policy.clone().or_else(|| (self.policy)(&provider));
            let refusals = entry
                .counters
                .refusals
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            states.push(EgressState {
                provider: provider.clone(),
                status: slot.status,
                hosts: planned.as_ref().map_or_default(|p| p.hosts.clone()),
                open_web: planned.is_some_and(|p| p.open_web),
                since: slot.since,
                restarts: slot.restarts,
                problem: slot.problem.clone(),
                admitted: entry.counters.admitted.load(Ordering::SeqCst),
                refused: entry.counters.refused.load(Ordering::SeqCst),
                refusals: refusals.iter().cloned().collect(),
            });
        }
        states
    }

    /// Health checks every `every`, on the runtime this is called from.
    pub fn start(self: &Arc<Self>, every: Duration) {
        let mut health = self.health.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if health.is_some() || self.closed.load(Ordering::SeqCst) {
            return;
        }
        let me = Arc::downgrade(self);
        *health = Some(tokio::spawn(async move {
            loop {
                tokio::time::sleep(every).await;
                let Some(me) = me.upgrade() else { return };
                me.check().await;
            }
        }));
    }

    /// Stops the checks and every proxy.
    pub async fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
        if let Some(health) = self
            .health
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
        {
            health.abort();
        }
        let entries: Vec<Arc<Entry>> = self
            .slots
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .values()
            .cloned()
            .collect();
        for entry in entries {
            let mut slot = entry.slot.lock().await;
            if let Some(proxy) = slot.proxy.take() {
                proxy.close().await;
            }
            slot.status = EgressStatus::Stopped;
        }
    }

    async fn ensure(&self, provider: &str, slot: &mut Slot, counters: &Arc<Counters>, wait: bool) -> Result<(), Error> {
        if self.closed.load(Ordering::SeqCst) {
            return Err(Error::refused("The server is stopping"));
        }
        let now = (self.clock)();
        let Some(wanted) = (self.policy)(provider) else {
            if let Some(proxy) = slot.proxy.take() {
                proxy.close().await;
            }
            slot.status = EgressStatus::Failed;
            let problem = format!("No hosts are declared for {provider}");
            slot.problem = Some(problem.clone());
            return Err(Error::refused(problem));
        };
        if let Some(proxy) = slot.proxy.take() {
            let unhealthy = self.health(&proxy).await;
            if unhealthy.is_none() && slot.policy.as_ref() == Some(&wanted) {
                slot.proxy = Some(proxy);
                return Ok(());
            }
            proxy.close().await;
            if let Some(why) = unhealthy {
                slot.restarts += 1;
                slot.problem = Some(why);
                slot.status = EgressStatus::Restarting;
            }
        }
        if wait && slot.retry_at.is_some_and(|at| at > now) {
            return Ok(());
        }
        match self.start_proxy(provider, &wanted, counters).await {
            Ok(proxy) => {
                slot.proxy = Some(proxy);
                slot.policy = Some(wanted);
                slot.status = EgressStatus::Running;
                slot.since = Some(now);
                slot.failures = 0;
                slot.retry_at = None;
                Ok(())
            }
            Err(failure) => {
                slot.failures += 1;
                slot.retry_at = Some(now + pause(slot.failures));
                slot.status = EgressStatus::Failed;
                slot.since = Some(now);
                let problem = format!("The proxy could not start: {}", crate::take(failure.message(), 200));
                slot.problem = Some(problem.clone());
                Err(Error::refused(problem))
            }
        }
    }

    async fn start_proxy(
        &self,
        provider: &str,
        policy: &EgressPolicy,
        counters: &Arc<Counters>,
    ) -> Result<EgressProxy, Error> {
        let image = (self.image)().await?;
        let (counters, keep) = (Arc::clone(counters), self.keep);
        let listener: egress::Listener = Arc::new(move |event: &EgressEvent| observe(&counters, keep, event));
        egress::start(&self.runtime, provider, &image, policy, listener).await
    }

    /// Why a running proxy is not healthy, or `None`.
    async fn health(&self, proxy: &EgressProxy) -> Option<String> {
        if !proxy.running() {
            return Some("The proxy stopped".into());
        }
        let addresses = match self.runtime.addresses(proxy.container()).await {
            Ok(addresses) => addresses,
            Err(failure) => {
                // Docker answers 404 for a removed container; Podman, while still removing it, 500 "no such container".
                let message = failure.message();
                return Some(
                    if message.contains("returned 404") || message.contains("no such container") {
                        "The proxy stopped".into()
                    } else {
                        "The container engine did not answer".into()
                    },
                );
            }
        };
        let Ok(internal) = self.runtime.internal_network(&proxy.provider).await else {
            return Some("The container engine did not answer".into());
        };
        // A stopped container keeps its networks but loses its addresses, before its output ends.
        if !addresses.is_empty() && addresses.values().all(|a| a.trim().is_empty()) {
            return Some("The proxy stopped".into());
        }
        let Ok(outbound) = self.runtime.egress_network(&proxy.provider).await else {
            return Some("The container engine did not answer".into());
        };
        let mut names: Vec<&String> = addresses.keys().collect();
        names.sort();
        let mut wanted = vec![&internal, &outbound];
        wanted.sort();
        if names != wanted {
            return Some("The proxy left its networks".into());
        }
        let address = addresses.get(&internal).map_or("", String::as_str);
        if proxy.url != format!("http://{address}:{PORT}") {
            return Some("The proxy's address changed".into());
        }
        None
    }
}

fn observe(counters: &Counters, keep: usize, event: &EgressEvent) {
    if event.event == "open" && event.decision.as_deref() == Some("allow") {
        counters.admitted.fetch_add(1, Ordering::SeqCst);
    } else if event.decision.as_deref() == Some("deny") {
        counters.refused.fetch_add(1, Ordering::SeqCst);
        let mut refusals = counters
            .refusals
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        refusals.push_front(EgressRefusal {
            time: event.time.clone(),
            method: event.method.clone(),
            host: event.host.clone(),
            port: event.port.clone(),
            reason: event.reason.clone(),
        });
        refusals.truncate(keep);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_pause_grows_to_five_minutes() {
        let seconds: Vec<u64> = [1, 2, 3, 9, 10, 30]
            .iter()
            .map(|f| super::pause(*f).as_secs())
            .collect();
        assert_eq!(seconds, [1, 2, 4, 256, 300, 300]);
    }
}
