use std::sync::Arc;
use std::time::{Duration, SystemTime};

use wordperch_agents::supervisor::ImageFn;

use super::hosting::Hosting;
use super::router::{self, Answer, OpenRouter, Prepared, Receipt};
use super::task::{TaskRequest, TaskResult};
use super::{AccountProvider, AccountStatus, BoxFuture, Declaration, Disconnection, Failure, Problem, SignIn};
use wordperch_providers_api::gate::Usage;

mod containers;
mod image;
mod settings;

pub use containers::{OpenCodeContainers, Pin};
pub use image::{build_relay_image, bundled_relay, layout, plan, qualify, unpack, version_run};
pub use settings::{CONFIG_PROVIDER, PLACEHOLDER, config, environment, session_model};

pub const PROVIDER: &str = "openrouter";
pub const PROGRAM: &str = "opencode";
pub const BINARY: &str = "/opt/opencode/opencode";
pub const LABEL: &str = "dev.wordperch.opencode.sha256";
const MAX_BINARY: usize = 512 << 20;
pub const SECONDS: u64 = 180;

pub mod relay {
    pub const PORT: u16 = 8080;
    pub const BINARY: &str = "/relay";
    pub const LABEL: &str = "dev.wordperch.relay.sha256";
    pub const COMPLETIONS: [&str; 3] = ["/api/v1/chat/completions", "/api/v1/completions", "/api/v1/responses"];
    pub const GRACE: std::time::Duration = std::time::Duration::from_secs(10);
    pub const DRAINED: &str = "drained";
    pub const OVER_THE_LIMIT: &str = "limit";
    pub const UNDRAINED: &str = "The key relay's log did not end";
}

const LOG_END: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenCodeProblem {
    Sandbox,
    Model,
    Tool,
    Relay,
    Failed,
    Cancelled,
    Timeout,
    Busy,
}

#[derive(Debug, Clone)]
pub struct OpenCodeFailure {
    pub problem: OpenCodeProblem,
    pub detail: String,
    pub relay: Vec<RelayLine>,
}

impl OpenCodeFailure {
    fn new(problem: OpenCodeProblem, detail: impl Into<String>) -> Self {
        Self {
            problem,
            detail: detail.into(),
            relay: Vec::new(),
        }
    }
}

fn sandbox(error: &wordperch_agents::Error) -> OpenCodeFailure {
    OpenCodeFailure::new(OpenCodeProblem::Sandbox, error.message())
}

#[derive(Clone)]
pub struct RelayLine(router::Object);

impl std::fmt::Debug for RelayLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RelayLine({:?}, {:?})", self.event(), self.path())
    }
}

impl RelayLine {
    pub fn parse(line: &str) -> Option<Self> {
        router::object(line).map(Self)
    }

    pub fn event(&self) -> Option<String> {
        router::text(&self.0, "event")
    }

    pub fn path(&self) -> Option<String> {
        router::text(&self.0, "path")
    }

    pub fn host(&self) -> Option<String> {
        router::text(&self.0, "host")
    }

    pub fn decision(&self) -> Option<String> {
        router::text(&self.0, "decision")
    }

    pub fn status(&self) -> Option<i64> {
        let raw = self.0.get("status")?.get().trim();
        let content = if raw.starts_with('"') {
            serde_json::from_str::<String>(raw).ok()?
        } else {
            raw.to_owned()
        };
        content.parse().ok()
    }

    pub fn over_the_limit(&self) -> bool {
        self.decision().as_deref() == Some("deny")
            && router::text(&self.0, "reason").as_deref() == Some(relay::OVER_THE_LIMIT)
    }

    pub fn generation(&self) -> Option<String> {
        router::text(&self.0, "generation")
    }

    pub fn outcome(&self) -> Option<String> {
        router::text(&self.0, "outcome")
    }

    pub fn usage(&self) -> Option<router::Object> {
        router::field_object(&self.0, "usage")
    }

    pub fn completion(&self) -> bool {
        self.event().is_none()
            && self.path().is_some_and(|p| relay::COMPLETIONS.contains(&p.as_str()))
            && router::text(&self.0, "method").as_deref() == Some("POST")
    }
}

#[derive(Debug, Clone)]
pub struct OpenCodeOutcome {
    pub text: String,
    pub relay: Vec<RelayLine>,
}

impl OpenCodeOutcome {
    pub fn completions(&self) -> Vec<&RelayLine> {
        self.relay
            .iter()
            .filter(|l| l.completion() && l.decision().as_deref() == Some("allow"))
            .collect()
    }
}

pub type ReaderRoute =
    Arc<dyn Fn(String, Option<String>) -> BoxFuture<'static, Result<OpenRouter, Failure>> + Send + Sync>;

pub fn declaration() -> Declaration {
    Declaration {
        cost: "With Free models only on, WordPerch checks that the endpoint's every price is zero before sending. \
               Turned off, a zero-retention endpoint answers from your own credits, within the limits you set. A key \
               without a credit limit is refused."
            .into(),
        data_handling: "The passages go through the AI sandbox on this server to OpenRouter and the one endpoint WordPerch names. Your key \
                        stays in your vault on this server and never enters the sandbox."
            .into(),
        via: None,
        ..router::declaration()
    }
}

#[derive(Clone)]
pub struct OpenCodeProvider {
    router: OpenRouter,
    hosting: Hosting,
    relay: ImageFn,
    for_reader: ReaderRoute,
    seconds: u64,
    declaration: Arc<Declaration>,
}

impl std::fmt::Debug for OpenCodeProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OpenCodeProvider")
    }
}

fn fixed_route(fixed: OpenRouter) -> ReaderRoute {
    Arc::new(move |_, _| {
        let route = fixed.clone();
        Box::pin(async move { Ok(route) })
    })
}

impl OpenCodeProvider {
    pub fn new(router: OpenRouter, hosting: Hosting, relay: ImageFn, for_reader: Option<ReaderRoute>) -> Self {
        let for_reader = for_reader.unwrap_or_else(|| fixed_route(router.clone()));
        Self {
            router,
            hosting,
            relay,
            for_reader,
            seconds: SECONDS,
            declaration: Arc::new(declaration()),
        }
    }

    #[must_use]
    pub fn seconds(mut self, seconds: u64) -> Self {
        self.seconds = seconds;
        self
    }

    async fn containers(&self) -> Result<OpenCodeContainers, Failure> {
        let built = async {
            let runtime = self
                .hosting
                .runtime()
                .map_err(|_| wordperch_agents::Error::refused(wordperch_agents::host::NO_ENGINE))?
                .clone();
            let facts = self.hosting.verified(PROGRAM).await?;
            let relay = (self.relay)().await?;
            let proxy = self.hosting.proxy(PROVIDER).await?;
            let harness = self.hosting.harness(PROGRAM).await?;
            Ok::<_, wordperch_agents::Error>((runtime, facts, relay, proxy, harness))
        };
        match built.await {
            Ok((runtime, facts, relay, proxy, harness)) => {
                OpenCodeContainers::new(runtime, &facts.image, &relay, &proxy, harness)
                    .map(|containers| containers.of_version(facts.version))
                    .map_err(|f| Failure::with(Problem::Unavailable, f.detail))
            }
            Err(failure) => {
                let reason = match failure.message() {
                    "" => "The container engine did not answer".to_owned(),
                    message => message.to_owned(),
                };
                self.hosting.runs.refused(PROGRAM, "other", &reason);
                Err(Failure::with(Problem::Unavailable, failure.message()))
            }
        }
    }

    async fn attempt(&self, mut request: TaskRequest) -> Result<TaskResult, Failure> {
        let route = (self.for_reader)(request.reader.clone(), request.model.clone()).await?;
        let desk = self.hosting.desk.connect(PROVIDER, &mut request).await;
        let desk = desk.map_err(|e| {
            self.hosting.runs.refused(PROGRAM, "other", e.message());
            Failure::with(Problem::Unavailable, e.message())
        })?;
        let prepared = route.prepare(&request).await?;
        if prepared.free_only && prepared.ceiling.signum() != 0 {
            return Err(Failure::with(Problem::Unavailable, "only free models run here"));
        }
        let containers = self.containers().await?;
        let mut ledger = Ledger::new(&self.hosting, prepared.format.name);
        let ran = containers
            .run(
                &prepared.key,
                &Pin {
                    model: &prepared.model,
                    body: &prepared.pinned(),
                    limits: prepared.limits,
                },
                (&prepared.prompt(), &desk, &request),
                request.patience(Duration::from_secs(self.seconds)).as_secs(),
            )
            .await;
        let outcome = match ran {
            Ok(outcome) => outcome,
            Err(failure) => {
                if failure.problem == OpenCodeProblem::Cancelled {
                    ledger.end("stopped", None);
                } else {
                    ledger.end("failed", Some(&failure.detail));
                }
                return Err(failed(&failure));
            }
        };
        self.settle(&route, &prepared, &request, &outcome, &mut ledger).await
    }

    async fn settle(
        &self,
        route: &OpenRouter,
        prepared: &Prepared,
        request: &TaskRequest,
        outcome: &OpenCodeOutcome,
        ledger: &mut Ledger<'_>,
    ) -> Result<TaskResult, Failure> {
        let completions = match receipts(outcome) {
            Ok(completions) => completions,
            Err(failure) => {
                ledger.end("failed", Some(&failure.problem.wire().to_uppercase()));
                return Err(failure);
            }
        };
        if let [only] = completions.as_slice() {
            (request.on_reference)(&only.id);
        }
        let settled = async {
            let answer = Answer {
                content: outcome.text.clone(),
                reasoning: String::new(),
                completions,
            };
            route.settle(prepared, &answer).await
        };
        match settled.await {
            Ok(result) => {
                ledger.end("completed", None);
                Ok(result)
            }
            Err(failure) => {
                ledger.end("failed", Some(&failure.problem.wire().to_uppercase()));
                Err(failure)
            }
        }
    }
}

struct Ledger<'a> {
    hosting: &'a Hosting,
    kind: &'static str,
    started: SystemTime,
    ended: bool,
}

impl<'a> Ledger<'a> {
    fn new(hosting: &'a Hosting, kind: &'static str) -> Self {
        Self {
            hosting,
            kind,
            started: SystemTime::now(),
            ended: false,
        }
    }

    fn end(&mut self, outcome: &str, reason: Option<&str>) {
        if !self.ended {
            self.ended = true;
            self.hosting
                .runs
                .ended(PROGRAM, self.kind, self.started, outcome, reason);
        }
    }
}

impl Drop for Ledger<'_> {
    fn drop(&mut self) {
        self.end("stopped", None);
    }
}

fn receipts(outcome: &OpenCodeOutcome) -> Result<Vec<Receipt>, Failure> {
    let unknown = |why: String| Failure::with(Problem::OutcomeUnknown, why);
    let completions = outcome.completions();
    if !completions.is_empty() && completions.iter().all(|c| c.status() == Some(429)) {
        return Err(Failure::with(Problem::Quota, "OpenRouter is rate limiting the model"));
    }
    if let Some(failure) = limited(&outcome.relay) {
        return Err(failure);
    }
    let denied = outcome.relay.iter().any(|l| {
        l.decision().as_deref() == Some("deny") && l.path().is_some_and(|p| relay::COMPLETIONS.contains(&p.as_str()))
    });
    if denied {
        return Err(Failure::with(
            Problem::Failed,
            "the key relay refused a completion from OpenCode",
        ));
    }
    if completions.is_empty() {
        return Err(unknown("OpenRouter's program sent no completion".into()));
    }
    completions.into_iter().map(completed).collect()
}

fn limited(log: &[RelayLine]) -> Option<Failure> {
    if !log.iter().any(RelayLine::over_the_limit) {
        return None;
    }
    let sent = log
        .iter()
        .any(|l| l.completion() && l.decision().as_deref() == Some("allow"));
    Some(if sent {
        Failure::with(
            Problem::Failed,
            "the answer's next step could have passed the reader's spending limit",
        )
    } else {
        Failure::with(
            Problem::Quota,
            "the answer's first step could have passed the reader's spending limit",
        )
    })
}

fn completed(completion: &RelayLine) -> Result<Receipt, Failure> {
    let unknown = |why: String| Failure::with(Problem::OutcomeUnknown, why);
    let id = completion
        .generation()
        .filter(|g| router::generation_shaped(g))
        .ok_or_else(|| unknown("the completion has no generation id".into()))?;
    if completion.status() != Some(200) || completion.outcome().as_deref() != Some("complete") {
        return Err(unknown(format!("{id}: the completion didn't finish")));
    }
    let usage = completion.usage().ok_or_else(|| unknown(format!("{id}: no usage")))?;
    let input = router::count(&usage, "prompt_tokens").ok_or_else(|| unknown(format!("{id}: no prompt tokens")))?;
    let output =
        router::count(&usage, "completion_tokens").ok_or_else(|| unknown(format!("{id}: no completion tokens")))?;
    let cost = router::decimal(&usage, "cost").ok_or_else(|| unknown(format!("{id}: no cost")))?;
    Ok(Receipt {
        id,
        input,
        output,
        cost,
    })
}

fn failed(failure: &OpenCodeFailure) -> Failure {
    if let Some(limited) = limited(&failure.relay) {
        return limited;
    }
    let problem = match failure.problem {
        OpenCodeProblem::Sandbox | OpenCodeProblem::Relay => Problem::Unavailable,
        OpenCodeProblem::Busy => {
            if failure
                .relay
                .iter()
                .filter(|l| l.completion())
                .all(|l| l.status() == Some(429))
            {
                Problem::Quota
            } else {
                Problem::OutcomeUnknown
            }
        }
        OpenCodeProblem::Timeout
        | OpenCodeProblem::Model
        | OpenCodeProblem::Tool
        | OpenCodeProblem::Failed
        | OpenCodeProblem::Cancelled => Problem::OutcomeUnknown,
    };
    Failure::with(problem, failure.detail.clone())
}

impl AccountProvider for OpenCodeProvider {
    fn declaration(&self) -> &Declaration {
        &self.declaration
    }

    fn status<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<AccountStatus, Failure>> {
        self.router.status(reader)
    }

    fn begin_sign_in<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Box<dyn SignIn>, Failure>> {
        self.router.begin_sign_in(reader)
    }

    fn disconnect<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Disconnection, Failure>> {
        self.router.disconnect(reader)
    }

    fn run(&self, request: TaskRequest) -> BoxFuture<'_, Result<TaskResult, Failure>> {
        Box::pin(self.attempt(request))
    }

    fn usage<'a>(&'a self, reader: &'a str, reference: &'a str) -> BoxFuture<'a, Result<Option<Usage>, Failure>> {
        Box::pin(self.router.recorded(reader, reference))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_settings_deny_everything_but_the_pinned_model() {
        let settings = config("meta/muse:free", "http://10.89.0.2:8080/api/v1").unwrap();
        assert_eq!(settings["model"], "wordperch/meta/muse:free");
        assert_eq!(
            settings["permissions"],
            json!([
                {"action": "*", "resource": "*", "effect": "deny"},
                {"action": "wordperch_*", "resource": "*", "effect": "allow"}
            ])
        );
        assert_eq!(settings["providers"]["wordperch"]["settings"]["apiKey"], PLACEHOLDER);
        assert_eq!(settings["policies"].as_array().unwrap().len(), 27);
        assert_eq!(config(" meta/muse", "http://10.89.0.2:8080/api/v1"), Err("model"));
        assert_eq!(
            config("meta/muse", "http://relay:8080/api/v1"),
            Err("the relay is reached only at its internal address")
        );
        let env = environment("meta/muse", "http://10.89.0.2:8080/api/v1").unwrap();
        assert_eq!(env.len(), 19);
        for quiet in [
            "OPENCODE_DISABLE_AUTOUPDATE",
            "OPENCODE_DISABLE_MODELS_FETCH",
            "DO_NOT_TRACK",
        ] {
            assert_eq!(env[quiet], "1", "{quiet}");
        }
        assert!(!env.values().any(|v| v.contains("sk-or-")));
    }

    #[test]
    fn the_archive_holds_one_program() {
        assert_eq!(
            unpack(b"not gzip").unwrap_err(),
            "The OpenRouter program's archive is not a gzip'd tar"
        );
    }
}
