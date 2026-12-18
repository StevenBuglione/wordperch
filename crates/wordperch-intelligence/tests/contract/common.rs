//! What every provider's subject shares: the fake engine with a runtime and its hosting, and the passage.

#![allow(dead_code, reason = "each subject uses part of it")]

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::{Value, json};
use wordperch_agents::discovery::{self, EngineStatus};
use wordperch_agents::images::ImageFacts;
use wordperch_agents::runs::AgentRuns;
use wordperch_agents::runtime::AgentRuntime;
use wordperch_intelligence::providers::hosting::Hosting;
use wordperch_testkit::engine::{FakeEngine, Kind};
use wordperch_testkit::provider::{Disclosure, HarnessRecipe, LaunchMode, SignInMethod};

/// Synthetic text the stand-ins explain, and the exact words of it their grounded answers quote.
pub(crate) const PASSAGE: &str = "Elinor walked to the harbour at dawn because the letter asked her to come alone.";
pub(crate) const EVIDENCE: &str = "walked to the harbour at dawn";
pub(crate) const MEANING: &str = "Elinor goes to the harbour early, as the letter told her to.";
/// Words that are not in the passage, for an ungrounded answer.
pub(crate) const UNGROUNDED: &str = "rode away from the harbour";

pub(crate) fn id(reference: &str) -> String {
    format!("sha256:{}", wordperch_agents::sha256(reference.as_bytes()))
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The fake engine, a runtime on it and the owner's record of runs.
pub(crate) struct Bench {
    pub(crate) _dir: tempfile::TempDir,
    pub(crate) engine: FakeEngine,
    pub(crate) runtime: AgentRuntime,
    pub(crate) runs: Arc<AgentRuns>,
}

pub(crate) async fn engine() -> Bench {
    let dir = tempfile::tempdir().unwrap();
    let engine = FakeEngine::start(Kind::Podman, dir.path()).unwrap();
    let places = discovery::candidates(Some(dir.path()))[..2].to_vec();
    let status = discovery::detect(&places, false, discovery::current_uid()).await;
    assert!(matches!(status, EngineStatus::Ready { .. }), "{status:?}");
    let runtime = AgentRuntime::new(status, &[7u8; 32]).unwrap();
    engine.image("wp/prepare:test", json!({}));
    Bench {
        _dir: dir,
        engine,
        runtime,
        runs: Arc::new(AgentRuns::default()),
    }
}

impl Bench {
    /// Hosting for `program` in the image `image` (its id), as the server's verified plan gives it.
    pub(crate) fn hosting(&self, image: &str, program: &str, version: &str, sha256: &str) -> Hosting {
        let facts = ImageFacts {
            image: image.to_owned(),
            program: program.into(),
            version: version.into(),
            revision: "r".into(),
            sha256: sha256.into(),
        };
        Hosting {
            runtime: Some(self.runtime.clone()),
            verified: Arc::new(move |_| {
                let facts = facts.clone();
                Box::pin(async move { Ok(facts) })
            }),
            proxy: Arc::new(|_| Box::pin(async { Ok("http://10.89.0.2:3128".to_owned()) })),
            prepare: Arc::new(|| Box::pin(async { Ok(id("wp/prepare:test")) })),
            runs: Arc::clone(&self.runs),
        }
    }
}

/// A container's command, its arguments.
pub(crate) fn command(spec: &Value) -> Vec<String> {
    spec["Cmd"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// The reader's volume a container mounts.
pub(crate) fn volume(spec: &Value) -> Option<String> {
    spec["HostConfig"]["Mounts"]
        .as_array()?
        .iter()
        .find(|m| m["Type"] == "volume")
        .and_then(|m| m["Source"].as_str())
        .map(str::to_owned)
}

/// A harness recipe with Kotlin's defaults for what it leaves out.
pub(crate) fn recipe(program: &str, version: &str, source: &str, sha256: &str, launch: LaunchMode) -> HarnessRecipe {
    HarnessRecipe {
        program: program.into(),
        version: version.into(),
        source: source.into(),
        sha256: Some(sha256.into()),
        signature: None,
        base_image: None,
        launch,
        egress: Vec::new(),
        tools: Vec::new(),
        sign_in: SignInMethod::PasteCode,
        unmodified: true,
        memory_mib: 1024,
        processes: 256,
    }
}

pub(crate) fn disclosure(cost: &str, data_handling: &str, licensing: &str, sign_in: &str) -> Disclosure {
    Disclosure {
        cost: cost.into(),
        data_handling: data_handling.into(),
        licensing: licensing.into(),
        sign_in: Some(sign_in.into()),
    }
}

pub(crate) fn hosts(list: &[&str]) -> Vec<String> {
    list.iter().map(|h| (*h).to_owned()).collect()
}
