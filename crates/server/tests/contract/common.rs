#![allow(dead_code, reason = "each subject uses part of it")]

use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::{Map, Value, json};
use wordperch_agents::discovery::{EngineSocket, EngineStatus};
use wordperch_agents::images::ImageFacts;
use wordperch_agents::runs::AgentRuns;
use wordperch_agents::runtime::{AgentRuntime, Installation};
use wordperch_agents::service::Engines;
use wordperch_intelligence::providers::hosting::Hosting;
use wordperch_testkit::engine::FakeEngine;
use wordperch_testkit::provider::{Disclosure, HarnessRecipe, LaunchMode, SignInMethod, TaskCapability};

pub(crate) const PASSAGE: &str = "Elinor walked to the harbour at dawn because the letter asked her to come alone.";
pub(crate) const EVIDENCE: &str = "walked to the harbour at dawn";
pub(crate) const MEANING: &str = "Elinor goes to the harbour early, as the letter told her to.";
pub(crate) const UNGROUNDED: &str = "rode away from the harbour";

pub(crate) fn id(reference: &str) -> String {
    format!("sha256:{}", wordperch_agents::sha256(reference.as_bytes()))
}

pub(crate) fn boxed<'a, T>(work: impl Future<Output = T> + Send + 'a) -> Pin<Box<dyn Future<Output = T> + Send + 'a>> {
    Box::pin(work)
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) struct Bench {
    pub(crate) _dir: tempfile::TempDir,
    pub(crate) engine: FakeEngine,
    pub(crate) runtime: AgentRuntime,
    pub(crate) runs: Arc<AgentRuns>,
}

pub(crate) async fn engine() -> Bench {
    let dir = tempfile::tempdir().unwrap();
    let engine = FakeEngine::start(dir.path()).unwrap();
    let status = Engines::at(vec![EngineSocket::private(engine.socket())]).detect().await;
    assert!(matches!(status, EngineStatus::Ready { .. }), "{status:?}");
    let runtime = AgentRuntime::new(status, &[7u8; 32], &Installation::named("test").unwrap()).unwrap();
    engine.image("wp/prepare:test", json!({}));
    Bench {
        _dir: dir,
        engine,
        runtime,
        runs: Arc::new(AgentRuns::default()),
    }
}

impl Bench {
    pub(crate) fn hosting(&self, image: &str, program: &str, version: &str, sha256: &str) -> Hosting {
        let facts = ImageFacts {
            image: image.to_owned(),
            program: program.into(),
            version: version.into(),
            revision: "r".into(),
            sha256: sha256.into(),
            signed: None,
        };
        Hosting {
            desk: wordperch_intelligence::providers::desk::Desk::at(
                wordperch_testkit::turns::ADDRESS,
                wordperch_testkit::turns::OneTurn::shared(),
            ),
            runtime: Some(self.runtime.clone()),
            verified: Arc::new(move |_| {
                let facts = facts.clone();
                Box::pin(async move { Ok(facts) })
            }),
            proxy: Arc::new(|_| Box::pin(async { Ok("http://10.89.0.2:3128".to_owned()) })),
            prepare: Arc::new(|| Box::pin(async { Ok(id("wp/prepare:test")) })),
            runs: Arc::clone(&self.runs),
            harnesses: crate::support::shelf::harnesses(),
        }
    }
}

pub(crate) fn command(spec: &Value) -> Vec<String> {
    spec["Cmd"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

pub(crate) fn volume(spec: &Value) -> Option<String> {
    spec.pointer("/HostConfig/Mounts")?
        .as_array()?
        .iter()
        .find(|m| m["Type"] == "volume")
        .and_then(|m| m["Source"].as_str())
        .map(str::to_owned)
}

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

pub(crate) fn fill(name: &str, schema: &Value, evidence: &str, subject: &str) -> Value {
    if let Some(first) = schema["enum"].as_array().and_then(|e| e.first()) {
        return first.clone();
    }
    match schema["type"].as_str() {
        Some("object") => {
            let properties = schema["properties"].as_object().cloned().unwrap_or_default();
            let filled: Map<String, Value> = properties
                .iter()
                .map(|(key, field)| (key.clone(), fill(key, field, evidence, subject)))
                .collect();
            Value::Object(filled)
        }
        Some("array") => json!([fill(name, &schema["items"], evidence, subject)]),
        _ => json!(match name {
            "evidence" | "quote" => evidence,
            "name" => subject,
            "prompt" => "Where does Elinor go at dawn?",
            "label" => "At the harbour",
            "partOfSpeech" => "verb",
            "translation" | "sentence" | "subtitle" => "",
            "facts" => "She goes at dawn.",
            "followUps" => "Why alone?",
            _ => MEANING,
        }),
    }
}

pub(crate) fn written_tasks() -> Vec<TaskCapability> {
    ["explain", "ask", "quiz", "recap", "xray", "word"]
        .into_iter()
        .map(|task| TaskCapability {
            prose: task == "ask",
            ..TaskCapability::text(task)
        })
        .collect()
}

pub(crate) fn uploaded(archive: &[u8], name: &str) -> Option<String> {
    let at = archive.windows(name.len()).position(|w| w == name.as_bytes())?;
    let digits = String::from_utf8_lossy(archive.get(at + 124..at + 135)?).into_owned();
    let size = usize::from_str_radix(digits.trim_matches(['\0', ' ']), 8).ok()?;
    String::from_utf8(archive.get(at + 512..at + 512 + size)?.to_vec()).ok()
}
