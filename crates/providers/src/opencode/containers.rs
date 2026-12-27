use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::Notify;
use tokio::time::Instant;
use wordperch_agents::images::PROGRAM_LABEL;
use wordperch_agents::process::ContainerProcess;
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::sandbox::{Network, Role, Run};
use wordperch_harness_api::{Loaded, OperationKind, Problem, Task};

use super::settings::{environment, ipv4, session_model};
use super::{
    BINARY, LOG_END, OpenCodeFailure, OpenCodeOutcome, OpenCodeProblem, PROGRAM, PROVIDER, RelayLine, relay, sandbox,
};
use crate::desk::Connected;
use crate::harness::{self, Listener, Listening, Program};
use crate::lines::Lines;
use crate::router::{Limits, Secret};
use crate::task::TaskRequest;

#[derive(Clone)]
pub struct OpenCodeContainers {
    runtime: AgentRuntime,
    image: String,
    relay_image: String,
    proxy: String,
    provider: String,
    version: String,
    harness: Arc<Loaded>,
}

impl std::fmt::Debug for OpenCodeContainers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OpenCodeContainers")
    }
}

fn image_id(id: &str) -> bool {
    id.strip_prefix("sha256:")
        .is_some_and(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

#[derive(Default)]
struct Cleanup(Mutex<Vec<Arc<ContainerProcess>>>);

impl Cleanup {
    fn keep(&self, process: ContainerProcess) -> Arc<ContainerProcess> {
        let process = Arc::new(process);
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Arc::clone(&process));
        process
    }

    async fn now(&self) {
        let all: Vec<_> = std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner));
        destroy_all(all).await;
    }
}

async fn destroy_all(all: Vec<Arc<ContainerProcess>>) {
    for process in all.iter().rev() {
        process.destroy().await;
    }
}

impl Drop for Cleanup {
    fn drop(&mut self) {
        let all: Vec<_> = std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner));
        if all.is_empty() {
            return;
        }
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn(destroy_all(all));
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Pin<'a> {
    pub model: &'a str,
    pub body: &'a Value,
    pub limits: Limits,
}

#[derive(Default)]
struct Log {
    lines: Mutex<Vec<RelayLine>>,
    ended: AtomicBool,
    wake: Notify,
}

impl Log {
    fn lines(&self) -> Vec<RelayLine> {
        self.lines.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn ended(&self) -> bool {
        self.ended.load(Ordering::SeqCst)
    }

    fn any(&self, test: impl Fn(&RelayLine) -> bool) -> bool {
        self.lines
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .any(test)
    }

    fn busy(&self) -> bool {
        self.any(|l| l.completion() && l.status() == Some(429))
    }

    async fn wait(&self, limit: Duration, test: impl Fn(&Self) -> bool) {
        let until = Instant::now() + limit;
        while !test(self) && !self.ended.load(Ordering::SeqCst) && Instant::now() < until {
            let _ = tokio::time::timeout(Duration::from_millis(50), self.wake.notified()).await;
        }
    }
}

struct Overheard {
    log: Arc<Log>,
    thoughts: Listening,
}

impl Listener for Overheard {
    fn reasoning(&self, text: &str, last: bool) {
        self.thoughts.reasoning(text, last);
    }

    fn stopped(&self) -> bool {
        self.log.busy()
    }
}

fn told(failure: &wordperch_harness_api::Failure) -> (OpenCodeProblem, String) {
    let problem = match failure.problem {
        Problem::NotAllowed => OpenCodeProblem::Tool,
        Problem::Cancelled => OpenCodeProblem::Cancelled,
        Problem::OutcomeUnknown => OpenCodeProblem::Timeout,
        Problem::Unavailable => OpenCodeProblem::Sandbox,
        Problem::SignedOut
        | Problem::Account
        | Problem::Failed
        | Problem::Unsupported
        | Problem::Credit
        | Problem::Quota => OpenCodeProblem::Failed,
    };
    let detail = failure.detail.as_deref().unwrap_or("didn't answer");
    (problem, format!("OpenRouter's program {detail}"))
}

fn read_log(process: &ContainerProcess, log: Arc<Log>) {
    drop(process.stderr());
    let Some(out) = process.stdout() else {
        log.ended.store(true, Ordering::SeqCst);
        return;
    };
    tokio::spawn(async move {
        let mut lines = Lines::new(out);
        while let Ok(Some(line)) = lines.next().await {
            if let Some(parsed) = RelayLine::parse(&line) {
                log.lines.lock().unwrap_or_else(PoisonError::into_inner).push(parsed);
                log.wake.notify_waiters();
            }
        }
        log.ended.store(true, Ordering::SeqCst);
        log.wake.notify_waiters();
    });
}

impl OpenCodeContainers {
    pub fn new(
        runtime: AgentRuntime,
        image: &str,
        relay_image: &str,
        proxy: &str,
        harness: Arc<Loaded>,
    ) -> Result<Self, OpenCodeFailure> {
        if !image_id(image) || !image_id(relay_image) {
            return Err(OpenCodeFailure::new(OpenCodeProblem::Sandbox, "Failed requirement."));
        }
        Ok(Self {
            runtime,
            image: image.to_owned(),
            relay_image: relay_image.to_owned(),
            proxy: proxy.to_owned(),
            provider: PROVIDER.to_owned(),
            version: String::new(),
            harness,
        })
    }

    #[must_use]
    pub fn of_version(mut self, version: String) -> Self {
        self.version = version;
        self
    }

    async fn internal(&self) -> Result<String, OpenCodeFailure> {
        self.runtime
            .internal_network(&self.provider)
            .await
            .map_err(|e| sandbox(&e))
    }

    pub async fn relay_run(&self, pin: &Pin<'_>) -> Result<Run, OpenCodeFailure> {
        let port = format!(":{}", relay::PORT);
        let body = pin.body.to_string();
        let (request, answer) = (pin.limits.request.plain(), pin.limits.answer.plain());
        let args = [
            "-listen",
            &port,
            "-key",
            "-",
            "-model",
            pin.model,
            "-body",
            &body,
            "-request-limit",
            &request,
            "-answer-limit",
            &answer,
        ];
        let mut run = Run::new(Role::Agent, &self.relay_image, &args, &self.provider);
        run.entrypoint = Some(vec![relay::BINARY.to_owned()]);
        run.network = Network::internal(&self.internal().await?, &self.proxy, Vec::new())
            .map_err(|r| OpenCodeFailure::new(OpenCodeProblem::Sandbox, r.0))?;
        run.memory_mib = 64;
        run.processes = 64;
        Ok(run)
    }

    pub async fn agent_run(&self, model: &str, relay: &str, tools: &str) -> Result<Run, OpenCodeFailure> {
        let mut run = Run::new(Role::Agent, &self.image, &["acp"], &self.provider);
        run.entrypoint = Some(vec![BINARY.to_owned()]);
        run.environment = environment(model, &format!("{relay}/api/v1"))
            .map_err(|why| OpenCodeFailure::new(OpenCodeProblem::Sandbox, why))?;
        run.network = Network::internal(&self.internal().await?, relay, vec![tools.to_owned()])
            .map_err(|r| OpenCodeFailure::new(OpenCodeProblem::Sandbox, r.0))?;
        Ok(run)
    }

    async fn start_relay(
        &self,
        key: &Secret,
        pin: &Pin<'_>,
        cleanup: &Cleanup,
        log: &Arc<Log>,
    ) -> Result<(Arc<ContainerProcess>, String), OpenCodeFailure> {
        let run = self.relay_run(pin).await?;
        let started = cleanup.keep(self.runtime.start(&run).await.map_err(|e| sandbox(&e))?);
        read_log(&started, Arc::clone(log));
        let bearer = zeroize::Zeroizing::new(json!({"bearer": key.reveal()}).to_string());
        drop(started.write(bearer.as_bytes()).await);
        started.close_input().await;
        log.wait(Duration::from_secs(30), |l| {
            l.any(|x| x.event().as_deref() == Some("start"))
        })
        .await;
        if !log.any(|x| x.event().as_deref() == Some("start")) {
            return Err(OpenCodeFailure::new(
                OpenCodeProblem::Relay,
                "The key relay did not start",
            ));
        }
        let network = self.internal().await?;
        let addresses = self
            .runtime
            .addresses(&started.container)
            .await
            .map_err(|e| sandbox(&e))?;
        let address = addresses
            .get(&network)
            .filter(|a| ipv4(a))
            .cloned()
            .ok_or_else(|| OpenCodeFailure::new(OpenCodeProblem::Relay, "The key relay has no internal address"))?;
        Ok((started, address))
    }

    pub async fn run(
        &self,
        key: &Secret,
        pin: &Pin<'_>,
        (prompt, desk, request): (&str, &Connected, &TaskRequest),
        seconds: u64,
    ) -> Result<OpenCodeOutcome, OpenCodeFailure> {
        let labels = self.runtime.labels(&self.image).await.map_err(|e| sandbox(&e))?;
        if labels.get(PROGRAM_LABEL).map(String::as_str) != Some(PROGRAM) {
            return Err(OpenCodeFailure::new(
                OpenCodeProblem::Sandbox,
                "The image is not an OpenRouter recipe image",
            ));
        }
        let cleanup = Cleanup::default();
        let log = Arc::new(Log::default());
        let (key_relay, address) = self.start_relay(key, pin, &cleanup, &log).await?;
        let run = self
            .agent_run(pin.model, &format!("http://{address}:{}", relay::PORT), &desk.address)
            .await?;
        let agent = cleanup.keep(self.runtime.start(&run).await.map_err(|e| sandbox(&e))?);
        let program = Program {
            process: Arc::clone(&agent),
            secrets: Vec::new(),
            version: self.version.clone(),
        };
        let task = Task {
            prompt: prompt.to_owned(),
            model: Some(session_model(pin.model)),
            tools: desk.tools.clone(),
            ..Task::default()
        };
        let limit = Duration::from_secs(seconds);
        let overheard = Overheard {
            log: Arc::clone(&log),
            thoughts: Listening::thoughts(request, self.harness.thinking(OperationKind::Task)),
        };
        let asked = harness::answer(&self.harness, program, task, limit, &overheard).await;
        let drained = drain(&agent, &key_relay, &log).await;
        cleanup.now().await;
        let (problem, detail) = match asked {
            Ok(answer) if drained => {
                return Ok(OpenCodeOutcome {
                    text: answer.text,
                    relay: log.lines(),
                });
            }
            Ok(_) => (OpenCodeProblem::Failed, relay::UNDRAINED.to_owned()),
            Err(_) if log.busy() && !drained => (OpenCodeProblem::Failed, relay::UNDRAINED.to_owned()),
            Err(_) if log.busy() => (
                OpenCodeProblem::Busy,
                "OpenRouter is rate limiting the model".to_owned(),
            ),
            Err(failure) => told(&failure),
        };
        Err(OpenCodeFailure {
            problem,
            detail,
            relay: log.lines(),
        })
    }
}

async fn drain(agent: &ContainerProcess, key_relay: &ContainerProcess, log: &Log) -> bool {
    agent.destroy().await;
    key_relay.stop(relay::GRACE).await;
    log.wait(LOG_END, |_| false).await;
    log.ended() && log.any(|l| l.event().as_deref() == Some(relay::DRAINED))
}
