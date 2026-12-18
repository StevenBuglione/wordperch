//! What the owner's AI page shows about the agent runtime (Kotlin `RuntimeStatus`, `AgentRuntimeProbe` and
//! `RuntimeReport.view`, #178): the engine, the rootful warning and each harness, with its images, last update check
//! and runs, and each provider's egress proxy. It holds no socket path or account detail, and only lists images:
//! it never creates, pulls or starts anything.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use std::time::{Duration, Instant, SystemTime};

use regex::Regex;
use serde_json::Value;
use wordperch_api::types as t;

use crate::discovery::{self, EngineFacts, EngineKind, EngineStatus};
use crate::engine::encode;
use crate::images::{ImageReport, PROGRAM_LABEL, ProgramImages, VERSION_LABEL};
use crate::runs::AgentRuns;
use crate::supervisor::{EgressState, EgressStatus};
use crate::updates::{Outcome, UpdateRecord};

#[allow(clippy::expect_used, reason = "fixed patterns")]
static PROGRAM: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[a-z][a-z0-9-]{0,39}$").expect("pattern"));

/// An agent program WordPerch can run, and the version its recipe expects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Harness {
    pub program: String,
    pub label: String,
    pub version: String,
}

impl Harness {
    pub fn new(program: &str, label: &str, version: &str) -> Self {
        Self {
            program: program.into(),
            label: label.into(),
            version: version.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarnessState {
    Ready,
    UpdateAvailable,
    NotInstalled,
    NeedsEngine,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarnessStatus {
    pub harness: Harness,
    pub installed: Option<String>,
    pub state: HarnessState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeReport {
    pub engine: Option<EngineFacts>,
    pub warning: Option<String>,
    pub unavailable: Option<String>,
    pub harnesses: Vec<HarnessStatus>,
}

fn needing(harnesses: &[Harness], reason: &str) -> RuntimeReport {
    RuntimeReport {
        engine: None,
        warning: None,
        unavailable: Some(reason.to_owned()),
        harnesses: harnesses
            .iter()
            .map(|h| HarnessStatus {
                harness: h.clone(),
                installed: None,
                state: HarnessState::NeedsEngine,
            })
            .collect(),
    }
}

/// The report over `status` (Kotlin `RuntimeStatus.report`).
pub async fn report(status: &EngineStatus, harnesses: &[Harness]) -> RuntimeReport {
    let (facts, engine, warning) = match status {
        EngineStatus::Ready { facts, engine, warning } => (facts, engine, warning),
        EngineStatus::Unavailable(reason) => return needing(harnesses, reason),
    };
    let Ok(found) = installed(engine, harnesses).await else {
        return needing(harnesses, "The container engine did not answer");
    };
    let statuses = harnesses
        .iter()
        .map(|harness| {
            let versions = found.get(&harness.program);
            let (installed, state) = match versions {
                Some(v) if v.contains(&harness.version) => (Some(harness.version.clone()), HarnessState::Ready),
                Some(v) if !v.is_empty() => (v.iter().max().cloned(), HarnessState::UpdateAvailable),
                _ => (None, HarnessState::NotInstalled),
            };
            HarnessStatus {
                harness: harness.clone(),
                installed,
                state,
            }
        })
        .collect();
    RuntimeReport {
        engine: Some(facts.clone()),
        warning: warning.clone(),
        unavailable: None,
        harnesses: statuses,
    }
}

/// Each program's installed versions, from the images' labels.
async fn installed(
    engine: &crate::engine::Engine,
    harnesses: &[Harness],
) -> Result<BTreeMap<String, BTreeSet<String>>, crate::Error> {
    let programs: BTreeSet<&str> = harnesses
        .iter()
        .map(|h| h.program.as_str())
        .filter(|p| PROGRAM.is_match(p))
        .collect();
    if programs.is_empty() {
        return Ok(BTreeMap::new());
    }
    let filter = encode(&format!("{{\"label\":[\"{PROGRAM_LABEL}\"]}}"));
    let path = format!("/images/json?filters={filter}");
    let images = engine
        .call_for("GET", &path, None, crate::engine::OK, Duration::from_secs(15))
        .await?
        .json()?;
    let images = images.as_array().ok_or_else(|| crate::Error::engine("not a list"))?;
    let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for image in images {
        let Some(labels) = image.get("Labels").and_then(Value::as_object) else {
            continue;
        };
        let text = |key: &str| labels.get(key).and_then(Value::as_str);
        let (Some(program), Some(version)) = (text(PROGRAM_LABEL), text(VERSION_LABEL)) else {
            continue;
        };
        if programs.contains(program) {
            found
                .entry(program.to_owned())
                .or_default()
                .insert(crate::take(version, 40));
        }
    }
    Ok(found)
}

/// The owner's probe (Kotlin `AgentRuntimeProbe.system`): looks for an engine at the standard places each time it
/// is asked, at most every ten seconds. A rootful engine is reported with its warning; whether agents may use it is
/// the runtime's call, and the runtime never does.
pub struct Probe {
    env: crate::host::Env,
    harnesses: Vec<Harness>,
    cached: tokio::sync::Mutex<Option<(Instant, RuntimeReport)>>,
}

impl std::fmt::Debug for Probe {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AgentRuntimeProbe")
    }
}

impl Probe {
    pub fn new(env: crate::host::Env, harnesses: Vec<Harness>) -> Self {
        Self {
            env,
            harnesses,
            cached: tokio::sync::Mutex::new(None),
        }
    }

    pub async fn report(&self) -> RuntimeReport {
        let mut cached = self.cached.lock().await;
        if let Some((at, report)) = cached.as_ref()
            && at.elapsed() < Duration::from_secs(10)
        {
            return report.clone();
        }
        let places = discovery::standard(&*self.env);
        let status = discovery::detect(&places, true, discovery::current_uid()).await;
        let fresh = report(&status, &self.harnesses).await;
        *cached = Some((Instant::now(), fresh.clone()));
        fresh
    }
}

fn epoch(time: SystemTime) -> i64 {
    match time.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_secs()).unwrap_or(i64::MAX),
        // Java's epochSecond floors a time before 1970.
        Err(e) => {
            let d = e.duration();
            let whole = i64::try_from(d.as_secs()).unwrap_or(i64::MAX);
            if d.subsec_nanos() > 0 { -whole - 1 } else { -whole }
        }
    }
}

fn wire<T: serde::de::DeserializeOwned>(name: &str) -> Option<T> {
    serde_json::from_value(Value::String(name.to_owned())).ok()
}

fn image_view(report: &ImageReport) -> t::AgentImage {
    t::AgentImage {
        digest: report.image.clone(),
        version: report.facts.as_ref().map(|f| f.version.clone()),
        revision: report.facts.as_ref().map(|f| f.revision.clone()),
        program_sha256: report.facts.as_ref().map(|f| f.sha256.clone()),
        verified: report.verified,
    }
}

fn check_view(record: &UpdateRecord) -> t::HarnessCheck {
    t::HarnessCheck {
        at: epoch(record.at),
        outcome: match record.outcome {
            Outcome::Updated => t::HarnessCheckOutcome::Updated,
            Outcome::Unchanged => t::HarnessCheckOutcome::Unchanged,
            Outcome::Failed => t::HarnessCheckOutcome::Failed,
            Outcome::WaitingForIdle => t::HarnessCheckOutcome::WaitingForIdle,
        },
        reasons: Some(record.reasons.clone()),
    }
}

/// One provider's proxy as the owner sees it (Kotlin `egressView`).
pub fn egress_view(label: &str, state: &EgressState) -> t::EgressView {
    t::EgressView {
        provider: state.provider.clone(),
        label: label.to_owned(),
        state: match state.status {
            EgressStatus::Stopped => t::EgressViewState::Stopped,
            EgressStatus::Running => t::EgressViewState::Running,
            EgressStatus::Restarting => t::EgressViewState::Restarting,
            EgressStatus::Failed => t::EgressViewState::Failed,
        },
        hosts: state.hosts.clone(),
        open_web: state.open_web,
        since: state.since.map(epoch),
        restarts: state.restarts,
        problem: state.problem.clone(),
        admitted: state.admitted,
        refused: state.refused,
        refusals: state
            .refusals
            .iter()
            .map(|r| t::EgressRefusalView {
                at: r.time.clone(),
                method: r.method.clone(),
                host: r.host.clone(),
                port: r.port.clone(),
                reason: r.reason.clone(),
            })
            .collect(),
    }
}

/// What the view is made of beside the report: the update schedule and last checks, the images (only with an
/// engine), each proxy with its label (only with an engine) and the runs.
#[derive(Debug, Default)]
pub struct ViewParts<'a> {
    pub schedule: &'a str,
    pub last: BTreeMap<String, UpdateRecord>,
    pub built: BTreeMap<String, ProgramImages>,
    pub egress: Vec<(String, EgressState)>,
    pub runs: Option<&'a AgentRuns>,
}

fn harness_view(status: &HarnessStatus, parts: &ViewParts<'_>) -> t::HarnessReadiness {
    let program = &status.harness.program;
    let built = parts.built.get(program);
    let runs = parts.runs.map_or_default(|r| r.last(program));
    t::HarnessReadiness {
        id: program.clone(),
        label: status.harness.label.clone(),
        version: status.harness.version.clone(),
        installed: status.installed.clone(),
        state: match status.state {
            HarnessState::Ready => t::HarnessReadinessState::Ready,
            HarnessState::UpdateAvailable => t::HarnessReadinessState::UpdateAvailable,
            HarnessState::NotInstalled => t::HarnessReadinessState::NotInstalled,
            HarnessState::NeedsEngine => t::HarnessReadinessState::NeedsEngine,
        },
        last_check: parts.last.get(program).map(check_view),
        image: built.and_then(|b| b.current.as_ref()).map(image_view),
        previous: built.and_then(|b| b.previous.as_ref()).map(image_view),
        runs: Some(
            runs.iter()
                .map(|run| t::AgentRun {
                    kind: wire(&run.kind).unwrap_or(t::AgentRunKind::Other),
                    started_at: epoch(run.started_at),
                    seconds: run.seconds,
                    outcome: wire(&run.outcome).unwrap_or(t::AgentRunOutcome::Failed),
                    reason: run.reason.clone(),
                })
                .collect(),
        ),
    }
}

/// The owner's view (Kotlin `RuntimeReport.view`), every field written as Ktor writes it.
pub fn view(report: &RuntimeReport, parts: &ViewParts<'_>) -> t::AgentRuntimeStatus {
    t::AgentRuntimeStatus {
        engine: report.engine.as_ref().map(|e| t::ContainerEngine {
            kind: match e.kind {
                EngineKind::Podman => t::ContainerEngineKind::Podman,
                EngineKind::Docker => t::ContainerEngineKind::Docker,
            },
            version: e.version.clone(),
            rootless: e.rootless,
            virtual_machine: e.virtual_machine,
        }),
        warning: report.warning.clone(),
        unavailable: report.unavailable.clone(),
        harnesses: report.harnesses.iter().map(|h| harness_view(h, parts)).collect(),
        updates: Some(if parts.schedule == "manual" {
            t::AgentRuntimeStatusUpdates::Manual
        } else {
            t::AgentRuntimeStatusUpdates::Daily
        }),
        egress: Some(if report.engine.is_none() {
            Vec::new()
        } else {
            parts
                .egress
                .iter()
                .map(|(label, state)| egress_view(label, state))
                .collect()
        }),
    }
}
