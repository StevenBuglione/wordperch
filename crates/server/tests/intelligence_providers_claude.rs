#![expect(clippy::unwrap_used, reason = "tests stop at the first failure")]

mod support {
    pub(crate) mod shelf;
    pub(crate) mod store;
    pub(crate) mod why;
}

mod claude_harness {
    mod early;
    mod image;
    mod kept_check;
    mod launcher;
    mod plan;
    mod refusals;
    mod sign_in;
    mod thinking;
}

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt as _;
use std::sync::Arc;
use std::time::Duration;
use wordperch_server::Domains;

use base64::Engine as _;
use serde_json::{Value, json};
use sha2::Digest as _;
use wordperch_agents::discovery::{EngineSocket, EngineStatus};
use wordperch_agents::images::{ImageFacts, ProgramSource};
use wordperch_agents::runs::AgentRuns;
use wordperch_agents::runtime::{AgentRuntime, Installation};
use wordperch_agents::service::Engines;
use wordperch_harness_api::AccountState;
use wordperch_providers::claude::BinaryRefusal::{Missing, NotAFile, Patched, SharedWrite, Unknown, Wrapper};
use wordperch_providers::claude::{
    self, ClaudeContainers, ClaudeModel, ClaudeProvider, CredentialsReport, Program, Step, Times,
};
use wordperch_providers::hosting::Hosting;
use wordperch_providers::readers::ReaderProviders;
use wordperch_providers::{AccountProvider, AccountStatus, Disconnection, Draft, Problem, Surface, TaskRequest};
use wordperch_testkit::engine::{FakeEngine, Transcript};

const PASSAGE: &str = "Elinor walked to the harbour at dawn because the letter asked her to come alone.";
const VERSION: &str = "2.1.337";
const URL: &str = "https://claude.ai/oauth/authorize?code=true&client_id=5eedc000-client&state=s";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, b| {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
        out
    })
}

fn id(reference: &str) -> String {
    format!("sha256:{}", hex(&sha2::Sha256::digest(reference.as_bytes())))
}

fn program_sha() -> String {
    "c1".repeat(32)
}

fn code() -> String {
    format!("{}#{}", "5eedc0de".repeat(3), "57a7e".repeat(4))
}

fn secret(kind: &str) -> String {
    format!("synthetic-{kind}-{}", "5e".repeat(12))
}

fn credentials(access: &str) -> String {
    json!({"claudeAiOauth": {"accessToken": access, "refreshToken": secret("refresh"), "expiresAt": 1_700_000_000_000_i64,
        "scopes": ["user:inference", "user:profile"], "subscriptionType": "max", "rateLimitTier": null}})
    .to_string()
}

struct World {
    _dir: tempfile::TempDir,
    engine: FakeEngine,
    runtime: AgentRuntime,
    runs: Arc<AgentRuns>,
    hosting: Hosting,
    image: String,
    prepare: String,
}

async fn world() -> World {
    world_running(VERSION).await
}

async fn world_running(version: &str) -> World {
    let dir = tempfile::tempdir().unwrap();
    let engine = FakeEngine::start(dir.path()).unwrap();
    let status = Engines::at(vec![EngineSocket::private(engine.socket())]).detect().await;
    assert!(matches!(status, EngineStatus::Ready { .. }), "{status:?}");
    let runtime = AgentRuntime::new(status, &[7u8; 32], &Installation::named("test").unwrap()).unwrap();
    engine.image(
        "wp/claude:test",
        json!({"dev.wordperch.harness": "claude", claude::LABEL: program_sha(), claude::LAUNCH_LABEL: "1a".repeat(32)}),
    );
    engine.image("wp/prepare:test", json!({}));
    let (image, prepare) = (id("wp/claude:test"), id("wp/prepare:test"));
    let runs = Arc::new(AgentRuns::default());
    let facts = ImageFacts {
        image: image.clone(),
        program: "claude".into(),
        version: version.into(),
        revision: "r".into(),
        sha256: program_sha(),
        signed: None,
    };
    let prepared = prepare.clone();
    let hosting = Hosting {
        desk: wordperch_providers::desk::Desk::at(
            wordperch_testkit::turns::ADDRESS,
            wordperch_testkit::turns::OneTurn::shared(),
        ),
        runtime: Some(runtime.clone()),
        verified: Arc::new(move |_| {
            let facts = facts.clone();
            Box::pin(async move { Ok(facts) })
        }),
        proxy: Arc::new(|_| Box::pin(async { Ok("http://10.89.0.2:3128".to_owned()) })),
        prepare: Arc::new(move || {
            let prepare = prepared.clone();
            Box::pin(async move { Ok(prepare) })
        }),
        runs: Arc::clone(&runs),
        harnesses: support::shelf::harnesses(),
    };
    World {
        _dir: dir,
        engine,
        runtime,
        runs,
        hosting,
        image,
        prepare,
    }
}

fn quick() -> Times {
    Times {
        status: Duration::from_secs(5),
        early: Duration::from_secs(3),
        sign_out: Duration::from_secs(5),
        address: Duration::from_secs(5),
        submit: Duration::from_secs(5),
        answer: Duration::from_secs(5),
    }
}

impl World {
    async fn emptied(&self) {
        for _ in 0..2_000 {
            if self.engine.containers() == 0 {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(self.engine.containers(), 0, "the dropped run's container is gone");
    }

    fn provider(&self) -> ClaudeProvider {
        ClaudeProvider::new(self.hosting.clone(), quick())
    }

    async fn volume(&self, reader: &str) -> String {
        self.runtime.volume("claude", reader, &self.prepare).await.unwrap()
    }

    fn status(&self, logged_in: bool, method: &str) {
        let reply = json!({"loggedIn": logged_in, "authMethod": method, "apiProvider": "firstParty",
            "email": "reader@example.invalid", "orgName": "Synthetic"});
        self.engine
            .queue(&self.image, Transcript::new(0).stdout(&format!("{reply}\n")));
    }

    fn ledger(&self) -> Vec<(String, String, Option<String>)> {
        self.runs
            .last("claude")
            .into_iter()
            .map(|r| (r.kind, r.outcome, r.reason))
            .collect()
    }

    fn created(&self) -> String {
        Value::Array(self.engine.created()).to_string()
    }

    fn claude_runs(&self) -> Vec<Value> {
        self.engine
            .created()
            .into_iter()
            .filter(|c| c["Image"] == self.image.as_str() && c["Cmd"].as_array().is_some_and(|a| !a.is_empty()))
            .collect()
    }
}

fn events(model: &str, output: &Value) -> String {
    let init = json!({"type": "system", "subtype": "init", "session_id": "s-5eedc000", "model": model,
        "claude_code_version": VERSION, "tools": ["StructuredOutput"], "slash_commands": [], "skills": [],
        "mcp_servers": [{"name": "wordperch", "status": "connected"}], "apiKeySource": "none", "permissionMode": "dontAsk", "cwd": "/work",
        "plugins": [{"name": "core", "path": "builtin"}]});
    [
        json!({"type": "system", "subtype": "status"}),
        init,
        json!({"type": "assistant", "session_id": "s-5eedc000", "message": {"model": model, "content": [
            {"type": "thinking", "thinking": "reading"},
            {"type": "tool_use", "id": "t1", "name": "StructuredOutput", "input": output}]}}),
        json!({"type": "user", "session_id": "s-5eedc000", "message": {"content": [{"type": "tool_result", "tool_use_id": "t1"}]}}),
        json!({"type": "rate_limit_event", "session_id": "s-5eedc000"}),
        json!({"type": "result", "session_id": "s-5eedc000", "subtype": "success", "is_error": false,
            "permission_denials": [], "structured_output": output}),
    ]
    .iter()
    .fold(String::new(), |mut out, e| {
        out.push_str(&e.to_string());
        out.push('\n');
        out
    })
}

fn grounded() -> Value {
    json!({"meaning": "Elinor goes to the harbour early, as the letter told her to.", "evidence": "walked to the harbour at dawn"})
}

#[test]
fn the_process_boundary_is_fixed() {
    assert!(Step::SignOut.writes() && !Step::Status.writes());
    assert_eq!(claude::environment()["CLAUDE_CONFIG_DIR"], "/profile");
    assert_eq!(ClaudeModel::of("opus"), Some(ClaudeModel::Opus));
    assert_eq!(ClaudeModel::of("gpt"), None);
    assert_eq!(
        claude::schema(),
        r#"{"type":"object","properties":{"meaning":{"type":"string","minLength":12,"maxLength":320},"evidence":{"type":"string","minLength":4,"maxLength":120}},"required":["meaning","evidence"],"additionalProperties":false}"#
    );
}

#[tokio::test]
async fn explain_returns_a_grounded_answer_from_the_readers_plan() {
    let world = world().await;
    let provider = world.provider();
    world.volume("ann").await;
    world.status(true, "claude.ai");
    world.engine.queue(
        &world.image,
        Transcript::new(0)
            .input()
            .stdout(&events("claude-sonnet-4-5", &grounded())),
    );
    let mut request = TaskRequest::new("ann", "explain", vec![PASSAGE.to_owned()]);
    request.model = Some("sonnet".to_owned());
    let result = provider.run(request).await.unwrap();
    assert_eq!(
        result.draft,
        Draft::Explanation {
            meaning: "Elinor goes to the harbour early, as the letter told her to.".into(),
            evidence: "walked to the harbour at dawn".into(),
        }
    );
    let explain = world.engine.inputs().last().cloned().unwrap();
    assert_eq!(
        explain.bytes,
        PASSAGE.as_bytes(),
        "the passage goes only to standard input"
    );
    assert!(!world.created().contains("Elinor"));
    let last = world.claude_runs().last().cloned().unwrap();
    assert!(last["Cmd"].as_array().unwrap().iter().any(|a| a == "sonnet"));
    let mut picked = TaskRequest::new("ann", "explain", vec![PASSAGE.to_owned()]);
    picked.model = Some("gpt-4".to_owned());
    assert_eq!(provider.run(picked).await.unwrap_err().problem, Problem::Unsupported);
    let unknown = TaskRequest::new("ann", "translate", vec![PASSAGE.to_owned()]);
    assert_eq!(provider.run(unknown).await.unwrap_err().problem, Problem::Unsupported);
    let bob = TaskRequest::new("bob", "explain", vec![PASSAGE.to_owned()]);
    assert_eq!(provider.run(bob).await.unwrap_err().problem, Problem::SignedOut);
    let provider = world.provider();
    world.status(true, "console");
    let other = TaskRequest::new("ann", "explain", vec![PASSAGE.to_owned()]);
    assert_eq!(provider.run(other).await.unwrap_err().problem, Problem::Account);
    world.status(true, "claude.ai");
    let ungrounded = json!({"meaning": "Elinor goes to the harbour early, as she was told.", "evidence": "rode away"});
    world.engine.queue(
        &world.image,
        Transcript::new(0).stdout(&events("claude-haiku-4-5", &ungrounded)),
    );
    let failed = provider
        .run(TaskRequest::new("ann", "explain", vec![PASSAGE.to_owned()]))
        .await
        .unwrap_err();
    assert_eq!(failed.problem, Problem::Failed);
    let kinds: Vec<String> = world.ledger().into_iter().map(|(k, _, _)| k).collect();
    assert!(kinds.contains(&"answer".to_owned()) && kinds.contains(&"status".to_owned()));
}

#[tokio::test]
async fn a_stopped_explain_kills_its_container() {
    let world = world().await;
    let provider = world.provider();
    world.volume("ann").await;
    world.status(true, "claude.ai");
    world.engine.queue(&world.image, Transcript::new(0).held());
    let run = provider.run(TaskRequest::new("ann", "explain", vec![PASSAGE.to_owned()]));
    let stopped = tokio::time::timeout(Duration::from_millis(500), run).await;
    assert!(stopped.is_err(), "the explain was still running");
    world.emptied().await;
}

#[tokio::test]
async fn turning_claude_off_kills_the_container_of_the_explain_that_is_running() {
    let world = world().await;
    world.volume("ann").await;
    world.status(true, "claude.ai");
    world.engine.queue(&world.image, Transcript::new(0).held());
    let on = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let switch = Arc::clone(&on);
    let readers = ReaderProviders::new(Arc::new(world.provider()))
        .while_offered(Arc::new(move || switch.load(std::sync::atomic::Ordering::SeqCst)));
    let (_dir, store) = support::store::store();
    let tasks = wordperch_intelligence::tasks::store::Tasks::new(Arc::clone(&store));
    let gated = wordperch_intelligence::gate::Gated {
        tasks: &tasks,
        current: None,
        link: None,
        library: &support::store::Open,
        runs: true,
    };
    let route = wordperch_providers::routes::claude(support::store::entry("claude", readers), &world.provider());
    let call = support::store::call(&route, "explain", 0);
    let request = support::store::study_explain(&[PASSAGE]);
    let run = wordperch_intelligence::gate::run_task::<Domains>(&gated, &route, call, request, false);
    let switching = async {
        while world.engine.containers() == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        on.store(false, std::sync::atomic::Ordering::SeqCst);
    };
    let (ended, ()) = tokio::join!(run, switching);
    assert_eq!(ended.unwrap_err().to_string(), "ai_provider_not_found");
    assert_ne!(support::store::receipt(&store).as_deref(), Some("started"));
    world.emptied().await;
}

#[tokio::test]
async fn an_explain_stopped_while_its_container_is_created_leaves_none_behind() {
    let world = world().await;
    let provider = world.provider();
    world.volume("ann").await;
    world.status(true, "claude.ai");
    provider.status("ann").await.unwrap();
    let before = world.engine.created().len();
    world.engine.slow_to_create(Duration::from_millis(400));
    world.engine.queue(&world.image, Transcript::new(0).held());
    let run = provider.run(TaskRequest::new("ann", "explain", vec![PASSAGE.to_owned()]));
    let creating = async {
        while world.engine.created().len() == before {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::select! {
        _ = run => panic!("the explain ended before it was stopped"),
        () = creating => {}
    }
    assert_eq!(
        world.engine.containers(),
        1,
        "the engine is still answering for this one"
    );
    world.emptied().await;
}

#[tokio::test]
async fn without_an_engine_every_step_is_refused_and_recorded() {
    let world = world().await;
    let mut hosting = world.hosting.clone();
    hosting.runtime = None;
    let provider = ClaudeProvider::new(hosting, quick());
    let refused = provider.status("ann").await.unwrap_err();
    assert_eq!(refused.problem, Problem::Unavailable);
    assert_eq!(refused.detail.as_deref(), Some(wordperch_agents::host::NO_ENGINE));
    assert_eq!(
        provider.begin_sign_in("ann").await.err().unwrap().problem,
        Problem::Unavailable
    );
    let ledger = world.ledger();
    assert_eq!(ledger[0].0, "other");
    assert_eq!(
        ledger[1],
        (
            "status".into(),
            "refused".into(),
            Some(wordperch_agents::host::NO_ENGINE.into())
        )
    );
    let readers = ReaderProviders::new(Arc::new(provider));
    assert_eq!(
        readers.status("ann").await.unwrap_err().to_string(),
        "claude_unavailable"
    );
}

#[tokio::test]
async fn a_study_explain_runs_through_the_gate_on_claudes_route() {
    use wordperch_intelligence::gate::{self, Gated};
    use wordperch_intelligence::tasks::model::Status;
    use wordperch_intelligence::tasks::store::Tasks;
    use wordperch_providers::routes;
    use wordperch_providers::task::StudyItem;

    let world = world().await;
    world.volume("ann").await;
    world.status(true, "claude.ai");
    world.engine.queue(
        &world.image,
        Transcript::new(0)
            .input()
            .stdout(&events("claude-haiku-4-5", &grounded())),
    );
    let (_dir, store) = support::store::store();
    let tasks = Tasks::new(Arc::clone(&store));
    let provider = world.provider();
    let readers = ReaderProviders::new(Arc::new(provider.clone()));
    let route = routes::claude(support::store::entry("claude", readers), &provider);
    let gated = Gated {
        tasks: &tasks,
        current: None,
        link: None,
        library: &support::store::Open,
        runs: true,
    };
    let call = support::store::call(&route, "explain", 0);
    let request = support::store::study_explain(&[PASSAGE]);
    let result = gate::run_task::<Domains>(&gated, &route, call, request, false)
        .await
        .unwrap();
    assert_eq!(
        result.draft,
        Draft::StudySet(vec![StudyItem {
            passage: 0,
            kind: "Meaning".into(),
            point: "Elinor goes to the harbour early, as the letter told her to.".into(),
            prompt: String::new(),
            quote: "walked to the harbour at dawn".into(),
        }])
    );
    assert_eq!(support::store::receipt(&store).as_deref(), Some("completed"));
    let task = tasks.get("ann", support::store::OP).unwrap().unwrap();
    assert_eq!(task.status, Status::Done);
    let provider = task.provider.unwrap();
    assert_eq!(
        (
            provider.label.as_str(),
            provider.monogram.as_str(),
            provider.account.as_deref(),
            provider.model.as_deref()
        ),
        ("Claude", "CL", Some("your plan"), Some("Haiku"))
    );
    let explain = world.engine.inputs().last().cloned().unwrap();
    assert_eq!(
        explain.bytes,
        PASSAGE.as_bytes(),
        "the one passage goes only to standard input"
    );
}
