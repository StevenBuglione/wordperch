#![expect(clippy::unwrap_used, reason = "tests stop at the first failure")]

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use tokio::io::AsyncReadExt as _;
use wordperch_agents::discovery::{EngineSocket, EngineStatus};
use wordperch_agents::egress::EgressPolicy;
use wordperch_agents::host::{AgentHost, SIGN_IN_AGAIN};
use wordperch_agents::images::{ImageLayout, ImageUpdate, MemoryLedger, ProgramSource, RecipeImages};
use wordperch_agents::recipes::ImageRecipe;
use wordperch_agents::recipes::book::Recipes;
use wordperch_agents::runtime::{AgentRuntime, Installation, Released};
use wordperch_agents::sandbox::{self, Network, Role, Run};
use wordperch_agents::service::Engines;
use wordperch_agents::supervisor::{EgressStatus, EgressSupervisor};
use wordperch_agents::tar::TarEntry;
use wordperch_testkit::engine::{FakeEngine, Transcript};

fn fixture(path: &str) -> Value {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/");
    serde_json::from_str(&std::fs::read_to_string(format!("{file}{path}")).unwrap()).unwrap()
}

fn image() -> String {
    format!("sha256:{}", "a1".repeat(32))
}

fn engines(socket: &std::path::Path) -> Engines {
    Engines::at(vec![EngineSocket::private(socket)])
}

async fn on_fake() -> (tempfile::TempDir, FakeEngine, AgentRuntime) {
    let dir = tempfile::tempdir().unwrap();
    let engine = FakeEngine::start(dir.path()).unwrap();
    let status = engines(engine.socket()).detect().await;
    assert!(matches!(status, EngineStatus::Ready { .. }), "{status:?}");
    let runtime = AgentRuntime::new(status, &[7u8; 32], &Installation::named("test").unwrap()).unwrap();
    (dir, engine, runtime)
}

fn vector(name: &str) -> Value {
    let vectors = fixture("intelligence/sandbox.json");
    vectors
        .get("specs")
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .find(|s| s["name"] == name)
        .unwrap()["spec"]
        .clone()
}

#[tokio::test]
async fn an_agent_runs_from_its_transcript_and_is_removed() {
    let (_dir, engine, runtime) = on_fake().await;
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
    let owned = sandbox::owned(vector("agent, no network"), "test");
    assert_eq!(engine.created()[0].to_string(), owned.to_string());
    let lines: Vec<String> = engine
        .requests()
        .iter()
        .map(wordperch_testkit::engine::Request::line)
        .collect();
    assert!(lines.contains(&"DELETE /containers/c1".to_owned()), "{lines:?}");
    assert!(
        lines.contains(&"GET /v4.0.0/libpod/containers/c1/json".to_owned()),
        "{lines:?}"
    );
}

#[tokio::test]
async fn a_weakened_container_is_refused_before_it_exists() {
    let (_dir, engine, runtime) = on_fake().await;
    let mut run = Run::new(Role::Agent, &image(), &["x"], "claude");
    run.user = "0:0".into();
    let refused = runtime.start(&run).await.unwrap_err();
    assert_eq!(refused.message(), "sandbox: the AGENT runs as a non-root user");
    assert_eq!(engine.created(), Vec::<Value>::new());
    assert!(
        runtime
            .start(&Run::new(Role::Agent, &image(), &["x"], "Claude"))
            .await
            .is_err()
    );
}

#[tokio::test]
async fn a_readers_volume_is_prepared_once_and_its_name_reveals_nothing() {
    let (_dir, engine, runtime) = on_fake().await;
    let volume = runtime.volume("claude", "alice", &image()).await.unwrap();
    assert!(volume.starts_with("wp-agent-claude-") && !volume.contains("alice"));
    assert!(runtime.has_volume("claude", "alice").await.unwrap());
    assert_eq!(runtime.volume("claude", "alice", &image()).await.unwrap(), volume);
    let created = engine.created();
    assert_eq!(created.len(), 1, "prepared once");
    let mut expected = sandbox::owned(vector("prepare"), "test");
    expected["HostConfig"]["Mounts"][0]["Source"] = json!(volume);
    expected["HostConfig"]["Memory"] = json!(64 << 20);
    expected["HostConfig"]["MemorySwap"] = json!(64 << 20);
    expected["HostConfig"]["PidsLimit"] = json!(16);
    assert_eq!(created[0], expected);
    runtime.remove_volume("claude", "alice").await.unwrap();
    assert!(!runtime.has_volume("claude", "alice").await.unwrap());
}

#[tokio::test]
async fn a_failed_preparation_removes_the_new_volume() {
    let (_dir, engine, runtime) = on_fake().await;
    engine.script(&image(), Transcript::new(1));
    let failure = runtime.volume("claude", "bob", &image()).await.unwrap_err();
    assert_eq!(
        failure.message(),
        "sandbox: the reader's volume could not be prepared (1)"
    );
    assert!(!runtime.has_volume("claude", "bob").await.unwrap());
}

#[tokio::test]
async fn files_are_staged_into_a_running_container() {
    let (_dir, engine, runtime) = on_fake().await;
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
        signed: None,
    }
}

#[tokio::test]
async fn images_are_built_verified_updated_and_rolled_back() {
    let (_dir, engine, runtime) = on_fake().await;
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
            reasons: vec!["The program does not match the recipe's checksum".into()],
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
async fn a_signed_recipes_image_keeps_its_limits_and_stops_with_its_trust() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use wordperch_agents::recipes::book::SignedRecipe;
    use wordperch_agents::recipes::document::Limits;
    let (_dir, engine, runtime) = on_fake().await;
    let trusted = Arc::new(AtomicBool::new(true));
    let trusts = Arc::clone(&trusted);
    let images = RecipeImages::new(
        runtime.clone(),
        Arc::new(MemoryLedger::default()),
        std::collections::BTreeSet::new(),
    )
    .trusting(Arc::new(move |_| trusts.load(Ordering::SeqCst)));
    let layout: wordperch_agents::images::LayoutFn = Arc::new(|bytes: &[u8]| {
        let files = vec![TarEntry::new("bin/stub", Some(bytes.to_vec()), 0o755).map_err(|e| e.0)?];
        Ok(ImageLayout::new(files, vec!["/bin/stub".into()]))
    });
    let passes: wordperch_agents::images::SmokeFn = Arc::new(|_| Box::pin(async { Vec::new() }));
    let source = ProgramSource::Bytes(b"one".to_vec());
    let limits = Limits {
        memory_mib: 512,
        processes: 64,
    };
    let mut signed = recipe(b"one", "1.0.0");
    signed.signed = Some(SignedRecipe {
        key: "0123456789abcdef".into(),
        hosts: vec!["claude.ai".into()],
        limits,
    });
    let bundled = recipe(b"one", "1.0.0");
    let ImageUpdate::Updated { image, .. } = images.update(&bundled, &source, &layout, &passes).await else {
        panic!("not updated");
    };
    images.update(&signed, &source, &layout, &passes).await;
    let facts = images.describe("stub").await.current.unwrap().facts.unwrap();
    assert_eq!(
        facts.signed, signed.signed,
        "the same image now follows the signed recipe"
    );
    trusted.store(false, Ordering::SeqCst);
    assert_eq!(
        images.verified("stub").await.unwrap_err().message(),
        "The image was built from a recipe this server no longer trusts"
    );
    engine.script(&image, Transcript::new(0));
    let limited = runtime.limited(Arc::new(move |asked| (asked == image).then_some(limits)));
    limited
        .create(&Run::new(Role::Agent, &facts.image, &["x"], "claude"))
        .await
        .unwrap();
    let body = engine.created().pop().unwrap();
    assert_eq!(body["HostConfig"]["PidsLimit"], 64);
    assert_eq!(body["HostConfig"]["Memory"], 512 << 20);
}

#[tokio::test]
async fn a_rolled_back_program_stays_back_until_a_newer_recipe_or_the_owner_asks() {
    use wordperch_agents::updates::{HarnessPlan, ImageUpdates, Outcome};
    let (_dir, _engine, runtime) = on_fake().await;
    let images = Arc::new(RecipeImages::new(
        runtime,
        Arc::new(MemoryLedger::default()),
        std::collections::BTreeSet::new(),
    ));
    let offered = Arc::new(std::sync::Mutex::new((b"one".to_vec(), "1.0.0", "000000000001")));
    let plans = Arc::clone(&offered);
    let plan = move || {
        let (bytes, version, revision) = plans.lock().unwrap().clone();
        let mut recipe = recipe(&bytes, version);
        recipe.revision = revision.into();
        vec![HarnessPlan {
            recipe,
            source: ProgramSource::Bytes(bytes),
            layout: Arc::new(|bytes: &[u8]| {
                let file = TarEntry::new("bin/stub", Some(bytes.to_vec()), 0o755).map_err(|e| e.0)?;
                Ok(ImageLayout::new(vec![file], vec!["/bin/stub".into()]))
            }),
            smoke: Arc::new(|_| Box::pin(async { Vec::new() })),
            helper: wordperch_agents::updates::no_helper(),
            unmanaged: false,
        }]
    };
    let idle: wordperch_agents::updates::BusyFn = Arc::new(|_| Box::pin(async { false }));
    let mut updates = ImageUpdates::new(images, Arc::new(plan), idle, Arc::new(SystemTime::now));
    updates.interval = Duration::ZERO;
    let daily = async || {
        let record = updates.tick().await.remove("stub").unwrap();
        (record.outcome, record.image.unwrap())
    };
    let (_, one) = daily().await;
    *offered.lock().unwrap() = (b"two".to_vec(), "2.0.0", "000000000002");
    let (outcome, two) = daily().await;
    assert_eq!(outcome, Outcome::Updated);
    assert_eq!(updates.rollback("stub").await.unwrap(), one);
    assert_eq!(
        daily().await,
        (Outcome::Unchanged, one.clone()),
        "the daily check leaves it"
    );
    *offered.lock().unwrap() = (b"three".to_vec(), "3.0.0", "000000000003");
    let (outcome, three) = daily().await;
    assert_eq!(outcome, Outcome::Updated);
    assert!(three != one && three != two);
    updates.rollback("stub").await.unwrap();
    let asked = updates.check_now("stub").await.unwrap();
    assert_eq!((asked.outcome, asked.image), (Outcome::Updated, Some(three)));
}

fn stub_plan(bytes: &'static [u8], version: &str) -> wordperch_agents::updates::HarnessPlan {
    wordperch_agents::updates::HarnessPlan {
        recipe: recipe(bytes, version),
        source: ProgramSource::Bytes(bytes.to_vec()),
        layout: Arc::new(|bytes: &[u8]| {
            let file = TarEntry::new("bin/stub", Some(bytes.to_vec()), 0o755).map_err(|e| e.0)?;
            Ok(ImageLayout::new(vec![file], vec!["/bin/stub".into()]))
        }),
        smoke: Arc::new(|_| Box::pin(async { Vec::new() })),
        helper: wordperch_agents::updates::no_helper(),
        unmanaged: false,
    }
}

fn updating(
    images: Arc<RecipeImages>,
    version: &'static str,
    bytes: &'static [u8],
) -> wordperch_agents::updates::ImageUpdates {
    let idle: wordperch_agents::updates::BusyFn = Arc::new(|_| Box::pin(async { false }));
    let plans = Arc::new(move || vec![stub_plan(bytes, version)]);
    wordperch_agents::updates::ImageUpdates::new(images, plans, idle, Arc::new(SystemTime::now))
}

fn recorded_apart(runtime: &AgentRuntime) -> RecipeImages {
    let ledger = Arc::new(MemoryLedger::default());
    RecipeImages::new(runtime.clone(), ledger, std::collections::BTreeSet::new())
}

#[tokio::test]
async fn an_installers_check_leaves_the_running_servers_image_alone() {
    let (_dir, _engine, runtime) = on_fake().await;
    let serving = Arc::new(recorded_apart(&runtime));
    updating(Arc::clone(&serving), "1.0.0", b"one")
        .check_now("stub")
        .await
        .unwrap();
    let checking = Arc::new(recorded_apart(&runtime).sharing_the_engine());
    updating(checking, "2.0.0", b"two").check_now("stub").await.unwrap();
    assert!(!serving.lost("stub").await);
}

#[tokio::test]
async fn an_image_that_went_missing_is_rebuilt_at_once() {
    let (_dir, _engine, runtime) = on_fake().await;
    let images = Arc::new(recorded_apart(&runtime));
    let updates = updating(Arc::clone(&images), "1.0.0", b"one");
    updates.mend().await;
    assert_eq!(images.current("stub").await, None, "nothing is installed unasked");
    let first = updates.check_now("stub").await.unwrap().image.unwrap();
    assert_eq!(runtime.release(&first).await.unwrap(), Released::Removed);
    assert!(images.lost("stub").await);
    updates.mend().await;
    assert!(images.current("stub").await.is_some());
}

#[tokio::test]
async fn the_egress_proxy_joins_both_networks_and_its_log_is_counted() {
    let (_dir, engine, runtime) = on_fake().await;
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
    let image_id = proxy_id.clone();
    let image: wordperch_agents::supervisor::ImageFn = Arc::new(move || {
        let id = image_id.clone();
        Box::pin(async move { Ok(id) })
    });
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
    assert_eq!(body["HostConfig"]["NetworkMode"], "wp-agent-claude-test-out");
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
    let (_dir, engine, runtime) = on_fake().await;
    assert_eq!(
        runtime.internal_network("codex").await.unwrap(),
        "wp-agent-codex-test-int"
    );
    assert_eq!(
        runtime.internal_network("codex").await.unwrap(),
        "wp-agent-codex-test-int"
    );
    assert_eq!(
        runtime.egress_network("codex").await.unwrap(),
        "wp-agent-codex-test-out"
    );
    let mut run = Run::new(Role::Agent, &image(), &["x"], "codex");
    run.network = Network::internal("wp-agent-codex-test-int", "http://10.89.0.2:3128", vec![]).unwrap();
    let held = Transcript::new(0).held();
    engine.script(&image(), held);
    let process = runtime.start(&run).await.unwrap();
    assert_eq!(runtime.count("codex", Role::Agent).await.unwrap(), 1);
    assert_eq!(runtime.count("claude", Role::Agent).await.unwrap(), 0);
    let addresses = runtime.addresses(&process.container).await.unwrap();
    assert_eq!(
        addresses,
        BTreeMap::from([("wp-agent-codex-test-int".into(), "10.89.0.2".into())])
    );
    process.destroy().await;
    assert_eq!(runtime.count("codex", Role::Agent).await.unwrap(), 0);
}

#[tokio::test]
async fn the_host_on_a_rootless_engine_reports_it_and_queues_the_owners_update() {
    let dir = tempfile::tempdir().unwrap();
    let engine = FakeEngine::start(dir.path()).unwrap();
    let state = tempfile::tempdir().unwrap();
    let host = open(engine.socket(), state.path()).await;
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

async fn open(socket: &std::path::Path, state: &std::path::Path) -> AgentHost {
    AgentHost::on(
        engines(socket),
        Arc::new(|_| None),
        state,
        waiting(),
        Recipes::only_bundled(),
    )
    .await
    .unwrap()
}

fn waiting() -> wordperch_agents::host::PlanSource {
    Arc::new(|_, env, hosting| wordperch_agents::host::waiting_plans(env, hosting))
}

#[tokio::test]
async fn the_front_doors_start_removes_what_the_last_start_left() {
    let dir = tempfile::tempdir().unwrap();
    let engine = FakeEngine::start(dir.path()).unwrap();
    engine.script(&image(), Transcript::new(0).held());
    let state = tempfile::tempdir().unwrap();
    let last = open(engine.socket(), state.path()).await.runtime.unwrap();
    let left = last
        .start(&Run::new(Role::Agent, &image(), &["x"], "claude"))
        .await
        .unwrap();
    assert_eq!(engine.containers(), 1);
    let elsewhere = tempfile::tempdir().unwrap();
    let asked = engine.requests().len();
    let none = open(&elsewhere.path().join("podman.sock"), state.path()).await;
    assert!(none.runtime.is_none());
    assert_eq!(engine.requests().len(), asked, "an engine not found is never asked");
    assert_eq!(engine.containers(), 1);
    let host = open(engine.socket(), state.path()).await;
    assert!(host.runtime.is_some());
    assert_eq!(engine.containers(), 0);
    drop(left);
}

#[tokio::test]
async fn an_owner_who_ran_ai_programs_in_docker_is_told_that_readers_sign_in_again() {
    let (_dir, engine, _) = on_fake().await;
    let warning = async |host: &AgentHost| host.view().await.warning;
    let fresh = tempfile::tempdir().unwrap();
    assert_eq!(warning(&open(engine.socket(), fresh.path()).await).await, None);
    assert_eq!(warning(&open(engine.socket(), fresh.path()).await).await, None);

    let moved = tempfile::tempdir().unwrap();
    std::fs::write(moved.path().join("agent-volume.key"), [7u8; 32]).unwrap();
    let host = open(engine.socket(), moved.path()).await;
    assert_eq!(warning(&host).await.as_deref(), Some(SIGN_IN_AGAIN));
    assert_eq!(
        warning(&open(engine.socket(), moved.path()).await).await.as_deref(),
        Some(SIGN_IN_AGAIN)
    );

    engine.script(&image(), Transcript::new(0));
    let runtime = host.runtime.clone().unwrap();
    runtime.volume("claude", "alice", &image()).await.unwrap();
    assert_eq!(warning(&host).await, None, "someone signed in again");
    runtime.remove_volume("claude", "alice").await.unwrap();
    assert_eq!(warning(&open(engine.socket(), moved.path()).await).await, None);
}
