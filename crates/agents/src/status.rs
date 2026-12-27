use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant, SystemTime};

use regex::Regex;
use serde_json::Value;
use wordperch_contract::types as t;

use crate::discovery::{EngineFacts, EngineStatus};
use crate::engine::encode;
use crate::getting;
use crate::images::{ImageReport, PROGRAM_LABEL, ProgramImages, VERSION_LABEL};
use crate::progress::{self, Phase};
use crate::recipes::document::AMD64;
use crate::runs::AgentRuns;
use crate::runtime::Installation;
use crate::runtime::claims::names_of;
use crate::service::Engines;
use crate::supervisor::{EgressState, EgressStatus};
use crate::updates::{Outcome, UpdateRecord};
use crate::{matches, pattern};

static PROGRAM: LazyLock<Option<Regex>> = LazyLock::new(|| pattern("^[a-z][a-z0-9-]{0,39}$"));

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

pub async fn report(
    status: &EngineStatus,
    harnesses: &[Harness],
    installation: Option<&Installation>,
) -> RuntimeReport {
    let (facts, engine) = match status {
        EngineStatus::Ready { facts, engine } => (facts, engine),
        EngineStatus::Unavailable(reason) => return needing(harnesses, reason),
    };
    let Ok(found) = installed(engine, harnesses, installation).await else {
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
        warning: None,
        unavailable: None,
        harnesses: statuses,
    }
}

async fn installed(
    engine: &crate::engine::Engine,
    harnesses: &[Harness],
    installation: Option<&Installation>,
) -> Result<BTreeMap<String, BTreeSet<String>>, crate::Error> {
    let programs: BTreeSet<&str> = harnesses
        .iter()
        .map(|h| h.program.as_str())
        .filter(|p| matches(&PROGRAM, p))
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
        if installation.is_some_and(|installation| installation.only_others_claim(&names_of(image))) {
            continue;
        }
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

pub type HarnessesFn = Arc<dyn Fn(&str) -> Vec<Harness> + Send + Sync>;

pub struct Probe {
    engines: Engines,
    harnesses: HarnessesFn,
    installation: Option<Installation>,
    cached: tokio::sync::Mutex<Option<(Instant, u64, RuntimeReport)>>,
}

impl std::fmt::Debug for Probe {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AgentRuntimeProbe")
    }
}

impl Probe {
    pub fn new(engines: Engines, harnesses: HarnessesFn) -> Self {
        Self {
            engines,
            harnesses,
            installation: None,
            cached: tokio::sync::Mutex::new(None),
        }
    }

    #[must_use]
    pub fn on_behalf_of(mut self, installation: &Installation) -> Self {
        self.installation = Some(installation.clone());
        self
    }

    pub async fn report(&self, finished: u64) -> RuntimeReport {
        let mut cached = self.cached.lock().await;
        if let Some((at, seen, report)) = cached.as_ref()
            && *seen == finished
            && at.elapsed() < Duration::from_secs(10)
        {
            return report.clone();
        }
        let status = self.engines.detect().await;
        let platform = match &status {
            EngineStatus::Ready { facts, .. } => format!("linux/{}", facts.architecture),
            EngineStatus::Unavailable(_) => AMD64.to_owned(),
        };
        let mut fresh = report(&status, &(self.harnesses)(&platform), self.installation.as_ref()).await;
        fresh.unavailable = fresh
            .unavailable
            .map(|reason| getting::with(&reason, getting::here(&reason).as_ref()));
        *cached = Some((Instant::now(), finished, fresh.clone()));
        fresh
    }
}

pub(crate) fn epoch(time: SystemTime) -> i64 {
    match time.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_secs()).unwrap_or(i64::MAX),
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

#[derive(Debug, Default)]
pub struct ViewParts<'a> {
    pub schedule: &'a str,
    pub last: BTreeMap<String, UpdateRecord>,
    pub built: BTreeMap<String, ProgramImages>,
    pub egress: Vec<(String, EgressState)>,
    pub runs: Option<&'a AgentRuns>,
    pub installing: BTreeMap<String, Phase>,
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
        installing: parts.installing.get(program).copied().map(progress::view),
    }
}

pub fn view(report: &RuntimeReport, parts: &ViewParts<'_>) -> t::AgentRuntimeStatus {
    t::AgentRuntimeStatus {
        engine: report.engine.as_ref().map(|e| t::ContainerEngine {
            kind: t::ContainerEngineKind::Podman,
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
        recipes: None,
    }
}
