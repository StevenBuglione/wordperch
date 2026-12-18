//! The agent runtime against the testkit's fake engine, playing rootless Podman and rootless Docker (#268). No
//! program runs and no real engine is contacted: containers replay recorded transcripts.

#![allow(clippy::unwrap_used, reason = "tests stop at the first failure")]

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use tokio::io::AsyncReadExt as _;
use wordperch_agents::discovery::{self, EngineStatus};
use wordperch_agents::egress::EgressPolicy;
use wordperch_agents::images::{ImageLayout, ImageUpdate, MemoryLedger, ProgramSource, RecipeImages};
use wordperch_agents::recipes::ImageRecipe;
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::sandbox::{self, Network, Role, Run};
use wordperch_agents::supervisor::{EgressStatus, EgressSupervisor};
use wordperch_agents::tar::TarEntry;
use wordperch_testkit::engine::{FakeEngine, Kind, Transcript};

fn fixture(path: &str) -> Value {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/");
    serde_json::from_str(&std::fs::read_to_string(format!("{file}{path}")).unwrap()).unwrap()
}

fn image() -> String {
    format!("sha256:{}", "a1".repeat(32))
}

/// A runtime on a fake engine in a fresh folder; only that folder's rootless places are looked at.
async fn on_fake(kind: Kind) -> (tempfile::TempDir, FakeEngine, AgentRuntime) {
    let dir = tempfile::tempdir().unwrap();
    let engine = FakeEngine::start(kind, dir.path()).unwrap();
    let places = discovery::candidates(Some(dir.path()))[..2].to_vec();
    let status = discovery::detect(&places, false, discovery::current_uid()).await;
    assert!(matches!(status, EngineStatus::Ready { .. }), "{status:?}");
    let runtime = AgentRuntime::new(status, &[7u8; 32]).unwrap();
    (dir, engine, runtime)
}

fn kinds() -> [(Kind, &'static str); 2] {
    [(Kind::Podman, "podman"), (Kind::Docker, "docker")]
}

/// The fixture's create body for the run named `name` on `engine`.
fn vector(name: &str, engine: &str) -> Value {
    let vectors = fixture("intelligence/sandbox.json");
    vectors["specs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == name && s["engine"] == engine)
        .unwrap()["spec"]
        .clone()
}

#[tokio::test]
async fn an_agent_runs_from_its_transcript_and_is_removed() {
    for (kind, name) in kinds() {
        let (_dir, engine, runtime) = on_fake(kind).await;
        let hello = Transcript::from_json(&fixture("intelligence/engine/hello.json")).unwrap();
        engine.script(&image(), hello);
        let process = runtime
            .start(&Run::new(Role::Agent, &image(), &["claude", "-p"], "claude"))
            .await
            .unwrap();
        let (mut out, mut err) = (process.stdout().unwrap(), process.stderr().unwrap());
        process.close_input().await;
        let (mut stdout, mut stderr) = (String::new(), String::new());
        out.read_to_string(&mut stdout).await.unwrap();
        err.read_to_string(&mut stderr).await.unwrap();
        assert_eq!(process.wait().await, 3);
        assert!(stdout.contains("Mara left the key by the river."), "{stdout}");
        assert_eq!(stderr, "synthetic warning\n");
        // Byte for byte the body Kotlin sends, which the gate checked.
        assert_eq!(
            engine.created()[0].to_string(),
            vector("agent, no network", name).to_string()
        );
        let lines: Vec<String> = engine
            .requests()
            .iter()
            .map(wordperch_testkit::engine::Request::line)
            .collect();
        assert!(lines.contains(&"DELETE /containers/c1".to_owned()), "{lines:?}");
        assert_eq!(
            lines.iter().any(|l| l == "GET /v4.0.0/libpod/containers/c1/json"),
            kind == Kind::Podman
        );
    }
}

#[tokio::test]
async fn a_weakened_container_is_refused_before_it_exists() {
    let (_dir, engine, runtime) = on_fake(Kind::Podman).await;
    let mut run = Run::new(Role::Agent, &image(), &["x"], "claude");
    run.user = "0:0".into();
    let refused = runtime.start(&run).await.unwrap_err();
    assert_eq!(refused.message(), "sandbox: the AGENT runs as a non-root user");
    assert_eq!(engine.created(), [] as [serde_json::Value; 0]);
    assert!(
        runtime
            .start(&Run::new(Role::Agent, &image(), &["x"], "Claude"))
            .await
            .is_err()
    );
}

#[tokio::test]
async fn a_readers_volume_is_prepared_once_and_its_name_reveals_nothing() {
    for (kind, name) in kinds() {
        let (_dir, engine, runtime) = on_fake(kind).await;
        let volume = runtime.volume("claude", "alice", &image()).await.unwrap();
        assert!(volume.starts_with("wp-agent-claude-") && !volume.contains("alice"));
        assert!(runtime.has_volume("claude", "alice").await.unwrap());
        assert_eq!(runtime.volume("claude", "alice", &image()).await.unwrap(), volume);
        let created = engine.created();
        assert_eq!(created.len(), 1, "prepared once");
        let mut expected = vector("prepare", name);
        expected["HostConfig"]["Mounts"][0]["Source"] = json!(volume);
        expected["HostConfig"]["Memory"] = json!(64 << 20);
        expected["HostConfig"]["MemorySwap"] = json!(64 << 20);
        expected["HostConfig"]["PidsLimit"] = json!(16);
        assert_eq!(created[0], expected);
        runtime.remove_volume("claude", "alice").await.unwrap();
        assert!(!runtime.has_volume("claude", "alice").await.unwrap());
    }
}

#[tokio::test]
async fn a_failed_preparation_removes_the_new_volume() {
    let (_dir, engine, runtime) = on_fake(Kind::Docker).await;
    engine.script(&image(), Transcript::new(1));
    let failure = runtime.volume("claude", "bob", &image()).await.unwrap_err();
    assert_eq!(
        failure.message(),
        "sandbox: the reader's volume could not be prepared (1)"
    );
    assert!(!runtime.has_volume("claude", "bob").await.unwrap());
}

#[tokio::test]
async fn files_are_staged_only_on_podman() {
    let (_dir, engine, runtime) = on_fake(Kind::Docker).await;
    let refused = runtime.stage("c1", vec![0; 1024]).await.unwrap_err();
    assert!(refused.message().starts_with("Staged files need Podman"));
    drop(engine);
    let (_dir, engine, runtime) = on_fake(Kind::Podman).await;
    engine.script(&image(), Transcript::new(0).held());
    let process = runtime
        .start(&Run::new(Role::Agent, &image(), &["x"], "claude"))
        .await
        .unwrap();
    runtime.stage(&process.container, vec![0; 1024]).await.unwrap();
    process.destroy().await;
    assert_eq!(process.wait().await, wordperch_agents::process::KILLED);
}

fn recipe(bytes: &[u8], version: &str) -> ImageRecipe {
    ImageRecipe {
        program: "stub".into(),
        version: version.into(),
        sha256: wordperch_agents::sha256(bytes),
        revision: "0123456789ab".into(),
        base_image: None,
    }
}

#[tokio::test]
async fn images_are_built_verified_updated_and_rolled_back() {
    let (_dir, engine, runtime) = on_fake(Kind::Podman).await;
    let images = RecipeImages::new(
        runtime.clone(),
        Arc::new(MemoryLedger::default()),
        std::collections::BTreeSet::new(),
    );
    let layout: wordperch_agents::images::LayoutFn = Arc::new(|bytes: &[u8]| {
        let files = vec![TarEntry::new("bin/stub", Some(bytes.to_vec()), 0o755).map_err(|e| e.0)?];
        Ok(ImageLayout::new(files, vec!["/bin/stub".into()]))
    });
    let passes: wordperch_agents::images::SmokeFn = Arc::new(|_| Box::pin(async { Vec::new() }));
    let fails: wordperch_agents::images::SmokeFn =
        Arc::new(|_| Box::pin(async { vec!["Stub reported another version".into()] }));
    let first = recipe(b"one", "1.0.0");
    let source = ProgramSource::Bytes(b"one".to_vec());
    let ImageUpdate::Updated {
        image: one,
        previous: None,
    } = images.update(&first, &source, &layout, &passes).await
    else {
        panic!("not updated");
    };
    assert_eq!(images.verified("stub").await.unwrap(), one);
    let labels = runtime.labels(&one).await.unwrap();
    assert_eq!(labels["dev.wordperch.harness.version"], "1.0.0");
    assert_eq!(labels["dev.wordperch.agent"], "image");
    assert_eq!(
        images.update(&first, &source, &layout, &passes).await,
        ImageUpdate::Unchanged { image: one.clone() }
    );
    let mismatch = images
        .update(&first, &ProgramSource::Bytes(b"two".to_vec()), &layout, &passes)
        .await;
    assert_eq!(
        mismatch,
        ImageUpdate::Failed {
            reasons: vec!["The program does not match the recipe's SHA-256".into()],
            kept: Some(one.clone()),
        }
    );
    let second = recipe(b"two", "2.0.0");
    let two_source = ProgramSource::Bytes(b"two".to_vec());
    let failed = images.update(&second, &two_source, &layout, &fails).await;
    assert!(matches!(failed, ImageUpdate::Failed { kept: Some(ref k), .. } if *k == one));
    assert_eq!(
        runtime.images("dev.wordperch.harness", "stub").await.unwrap(),
        std::slice::from_ref(&one)
    );
    let ImageUpdate::Updated { image: two, previous } = images.update(&second, &two_source, &layout, &passes).await
    else {
        panic!("not updated");
    };
    assert_eq!(previous.as_ref(), Some(&one));
    let described = images.describe("stub").await;
    assert_eq!(described.current.unwrap().facts.unwrap().version, "2.0.0");
    assert!(described.previous.unwrap().verified);
    assert_eq!(images.rollback("stub").await.unwrap(), one);
    assert_eq!(images.verified("stub").await.unwrap(), one);
    assert_eq!(images.rollback("stub").await.unwrap(), two);
    assert_eq!(
        images.rollback("other").await.unwrap_err().message(),
        "There is no image of other to roll back"
    );
    let build = engine
        .requests()
        .into_iter()
        .find(|r| r.line() == "POST /build")
        .unwrap();
    assert!(
        build.target.contains("dockerfile=Containerfile&rm=1&forcerm=1&pull=0"),
        "{}",
        build.target
    );
}

#[tokio::test]
async fn the_egress_proxy_joins_both_networks_and_its_log_is_counted() {
    let (_dir, engine, runtime) = on_fake(Kind::Podman).await;
    let proxy = "localhost/wordperch-egress:0123456789abcdef";
    engine.image(proxy, json!({"dev.wordperch.agent": "image"}));
    let log = [
        r#"{"time":"2026-12-17T10:00:00Z","event":"open","id":1,"method":"CONNECT","host":"api.anthropic.com","port":"443","decision":"allow","mode":"allowlist"}"#,
        r#"{"time":"2026-12-17T10:00:01Z","event":"open","id":2,"method":"CONNECT","host":"example.com","port":"443","decision":"deny","reason":"host not allowed"}"#,
        r#"{"time":"2026-12-17T10:00:02Z","event":"close","id":1,"up":10,"down":20}"#,
    ];
    let mut transcript = Transcript::new(0).held();
    for line in log {
        transcript = transcript.stdout(&format!("{line}\n"));
    }
    let proxy_id = runtime.image(proxy).await.unwrap();
    engine.script(&proxy_id, transcript);
    let image: wordperch_agents::supervisor::ImageFn = {
        let id = proxy_id.clone();
        Arc::new(move || {
            let id = id.clone();
            Box::pin(async move { Ok(id) })
        })
    };
    let policy = |provider: &str| {
        (provider == "claude")
            .then(|| EgressPolicy::new(vec!["anthropic.com".into(), "*.anthropic.com".into()], false).unwrap())
    };
    let supervisor = EgressSupervisor::new(runtime.clone(), image, Arc::new(policy), Arc::new(SystemTime::now));
    let url = supervisor.url("claude").await.unwrap();
    assert_eq!(url, "http://10.89.0.2:3128");
    let body = engine.created().pop().unwrap();
    assert_eq!(
        body["Cmd"],
        json!(["-listen", ":3128", "-allow", "anthropic.com,*.anthropic.com"])
    );
    assert_eq!(body["HostConfig"]["NetworkMode"], "wp-agent-claude-out");
    sandbox::check(&body, Role::Proxy).unwrap();
    let mut states = Vec::new();
    for _ in 0..100 {
        states = supervisor.states(&["claude".into(), "codex".into()]).await;
        if states[0].refused == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(states[0].status, EgressStatus::Running);
    assert_eq!((states[0].admitted, states[0].refused), (1, 1));
    assert_eq!(states[0].refusals[0].host.as_deref(), Some("example.com"));
    assert_eq!(states[1].status, EgressStatus::Stopped);
    // A healthy proxy with the same policy is kept.
    supervisor.check().await;
    assert_eq!(supervisor.url("claude").await.unwrap(), url);
    assert_eq!(engine.created().len(), 1);
    let refused = supervisor.url("codex").await.unwrap_err();
    assert_eq!(refused.message(), "No hosts are declared for codex");
    supervisor.close().await;
    assert!(supervisor.url("claude").await.is_err());
}

#[tokio::test]
async fn networks_keep_their_isolation_and_the_count_reads_labels() {
    let (_dir, engine, runtime) = on_fake(Kind::Docker).await;
    assert_eq!(runtime.internal_network("codex").await.unwrap(), "wp-agent-codex-int");
    assert_eq!(runtime.internal_network("codex").await.unwrap(), "wp-agent-codex-int");
    assert_eq!(runtime.egress_network("codex").await.unwrap(), "wp-agent-codex-out");
    let mut run = Run::new(Role::Agent, &image(), &["x"], "codex");
    run.network = Network::internal("wp-agent-codex-int", "http://10.89.0.2:3128", vec![]).unwrap();
    let held = Transcript::new(0).held();
    engine.script(&image(), held);
    let process = runtime.start(&run).await.unwrap();
    assert_eq!(runtime.count("codex", Role::Agent).await.unwrap(), 1);
    assert_eq!(runtime.count("claude", Role::Agent).await.unwrap(), 0);
    let addresses = runtime.addresses(&process.container).await.unwrap();
    assert_eq!(
        addresses,
        BTreeMap::from([("wp-agent-codex-int".into(), "10.89.0.2".into())])
    );
    process.destroy().await;
    assert_eq!(runtime.count("codex", Role::Agent).await.unwrap(), 0);
}

#[tokio::test]
async fn the_host_on_a_rootless_engine_reports_it_and_queues_the_owners_update() {
    let dir = tempfile::tempdir().unwrap();
    let _engine = FakeEngine::start(Kind::Podman, dir.path()).unwrap();
    let run = dir.path().to_owned();
    let env: wordperch_agents::host::Env = Arc::new(move |name: &str| {
        // Only this folder's rootless places come before the fixed rootful ones, so nothing else is contacted.
        (name == "XDG_RUNTIME_DIR").then(|| run.display().to_string())
    });
    let plans: wordperch_agents::host::PlanSource =
        Arc::new(|_, env, hosting| wordperch_agents::host::waiting_plans(env, hosting));
    let state = tempfile::tempdir().unwrap();
    let host = wordperch_agents::host::AgentHost::system(env, state.path(), plans)
        .await
        .unwrap();
    assert!(state.path().join("agent-volume.key").is_file());
    let view = serde_json::to_value(host.view().await).unwrap();
    assert_eq!(view["engine"]["kind"], "podman");
    assert_eq!(view["engine"]["rootless"], true);
    assert_eq!(view["harnesses"][0]["id"], "claude");
    assert_eq!(view["harnesses"][0]["state"], "not_installed");
    assert_eq!(view["updates"], "daily");
    let egress: Vec<&str> = view["egress"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["state"].as_str().unwrap())
        .collect();
    assert_eq!(egress, ["stopped"; 3]);
    assert!(host.images.request("claude"));
    assert!(!host.images.request("nobody"));
    let mut last = None;
    for _ in 0..200 {
        last = host.images.last().remove("claude");
        if last.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let last = serde_json::to_value(last.unwrap().reasons).unwrap();
    assert_eq!(
        last,
        json!([format!(
            "The program could not be fetched: {}",
            wordperch_agents::host::VENDOR_WAITING
        )])
    );
    assert_eq!(
        host.images.rollback("claude").await.unwrap_err().message(),
        "There is no image of claude to roll back"
    );
    assert_eq!(host.images.rollback("nobody").await.unwrap(), None);
}

/// Only `dir`'s rootless places come before the fixed rootful ones, so no other engine is used.
fn env_in(dir: &std::path::Path) -> wordperch_agents::host::Env {
    let run = dir.to_owned();
    Arc::new(move |name: &str| (name == "XDG_RUNTIME_DIR").then(|| run.display().to_string()))
}

fn waiting() -> wordperch_agents::host::PlanSource {
    Arc::new(|_, env, hosting| wordperch_agents::host::waiting_plans(env, hosting))
}

/// The front door's start (S9): before its Kotlin child starts, the containers an earlier start left are removed,
/// then the host starts as `system` does. With no rootless engine found, nothing is asked of any engine.
#[tokio::test]
async fn the_front_doors_start_removes_what_the_last_start_left() {
    for (kind, _) in kinds() {
        let (dir, engine, runtime) = on_fake(kind).await;
        engine.script(&image(), Transcript::new(0).held());
        let left = runtime
            .start(&Run::new(Role::Agent, &image(), &["x"], "claude"))
            .await
            .unwrap();
        assert_eq!(engine.containers(), 1);
        let state = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        let asked = engine.requests().len();
        let none = wordperch_agents::host::AgentHost::system_swept(env_in(elsewhere.path()), state.path(), waiting())
            .await
            .unwrap();
        assert!(none.runtime.is_none());
        assert_eq!(engine.requests().len(), asked, "an engine not found is never asked");
        assert_eq!(engine.containers(), 1);
        let host = wordperch_agents::host::AgentHost::system_swept(env_in(dir.path()), state.path(), waiting())
            .await
            .unwrap();
        assert!(host.runtime.is_some());
        assert_eq!(engine.containers(), 0, "{kind:?}");
        drop(left);
    }
}
