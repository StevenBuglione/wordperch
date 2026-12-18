//! Readers' OpenRouter keys run through OpenCode (Kotlin `OpenCodeProviderTest`, `OpenCodeTest`) on the testkit's
//! fake engine, with a stand-in for OpenRouter's JSON API on the loopback. No program runs, no real engine or host
//! is contacted, and every key is synthetic and built from pieces. The relay and OpenCode replay transcripts; the
//! relay's standard input and OpenCode's ACP requests are read at the transcripts' read points.

#![allow(clippy::unwrap_used, reason = "tests stop at the first failure")]

mod support {
    pub(crate) mod keys;
    pub(crate) mod router;
    pub(crate) mod store;
}

use std::io::Write as _;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use support::keys::Keys;
use support::router::{self, MODEL, Router};
use wordperch_agents::discovery::{self, EngineStatus};
use wordperch_agents::host::{Env, OPENCODE_WAITING};
use wordperch_agents::images::{ImageFacts, ProgramSource};
use wordperch_agents::runs::AgentRuns;
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::supervisor::ImageFn;
use wordperch_agents::tar::{self, TarEntry};
use wordperch_intelligence::providers::hosting::Hosting;
use wordperch_intelligence::providers::opencode::{self, OpenCodeProvider};
use wordperch_intelligence::providers::router::{
    ANY, Decimal, OpenRouter, ReaderKeys as _, Reconciliation, Retention, RouterRoute,
};
use wordperch_intelligence::providers::{AccountProvider, Draft, Problem, TaskRequest};
use wordperch_testkit::engine::{FakeEngine, Input, Kind, Transcript};

const PASSAGE: &str = "Elinor walked to the harbour at dawn because the letter asked her to come alone.";
const OPENCODE: &str = "wp/opencode:test";
const RELAY: &str = "wp/relay:test";

fn id(reference: &str) -> String {
    format!("sha256:{}", wordperch_agents::sha256(reference.as_bytes()))
}

fn generation() -> String {
    format!("gen-{}-{}", 1_766_000_000, "5eedc0de".repeat(2))
}

struct World {
    dir: tempfile::TempDir,
    engine: FakeEngine,
    stand_in: Router,
    keys: Arc<Keys>,
    runs: Arc<AgentRuns>,
    hosting: Hosting,
    relay: ImageFn,
}

async fn world() -> World {
    let dir = tempfile::tempdir().unwrap();
    let engine = FakeEngine::start(Kind::Podman, dir.path()).unwrap();
    let places = discovery::candidates(Some(dir.path()))[..2].to_vec();
    let status = discovery::detect(&places, false, discovery::current_uid()).await;
    assert!(matches!(status, EngineStatus::Ready { .. }), "{status:?}");
    let runtime = AgentRuntime::new(status, &[7u8; 32]).unwrap();
    engine.image(OPENCODE, json!({"dev.wordperch.harness": "opencode"}));
    engine.image(RELAY, json!({}));
    let runs = Arc::new(AgentRuns::default());
    let facts = ImageFacts {
        image: id(OPENCODE),
        program: "opencode".into(),
        version: opencode::VERSION.into(),
        revision: "r".into(),
        sha256: "00".repeat(32),
    };
    let hosting = Hosting {
        runtime: Some(runtime),
        verified: Arc::new(move |_| {
            let facts = facts.clone();
            Box::pin(async move { Ok(facts) })
        }),
        proxy: Arc::new(|_| Box::pin(async { Ok("http://10.89.0.2:3128".to_owned()) })),
        prepare: Arc::new(|| Box::pin(async { Ok(id("wp/prepare:test")) })),
        runs: Arc::clone(&runs),
    };
    World {
        dir,
        engine,
        stand_in: Router::start().await,
        keys: Keys::with("ann", &router::good()),
        runs,
        hosting,
        relay: Arc::new(|| Box::pin(async { Ok(id(RELAY)) })),
    }
}

impl World {
    fn provider(&self) -> OpenCodeProvider {
        let route = RouterRoute::new(MODEL, ANY, Decimal::parse("0.01").unwrap(), Retention::FreeSample).unwrap();
        let reconciliation = Reconciliation {
            reads: 3,
            pause: Duration::from_millis(20),
        };
        let openrouter =
            OpenRouter::new(self.keys.clone(), route, &self.stand_in.base, true).reconciliation(reconciliation);
        OpenCodeProvider::new(openrouter, self.hosting.clone(), Arc::clone(&self.relay), None).seconds(10)
    }

    fn relay_inputs(&self) -> Vec<Input> {
        self.engine
            .inputs()
            .into_iter()
            .filter(|i| i.image == id(RELAY))
            .collect()
    }

    /// The ACP messages OpenCode read, in order.
    fn acp(&self) -> Vec<Value> {
        self.engine
            .inputs()
            .into_iter()
            .filter(|i| i.image == id(OPENCODE))
            .filter_map(|i| serde_json::from_slice(&i.bytes).ok())
            .collect()
    }

    fn created_agents(&self) -> usize {
        self.engine
            .created()
            .iter()
            .filter(|c| c["Image"] == json!(id(OPENCODE)))
            .count()
    }

    fn outcomes(&self) -> Vec<String> {
        self.runs.last("opencode").into_iter().map(|r| r.outcome).collect()
    }
}

fn line(value: &Value) -> String {
    format!("{value}\n")
}

fn completion(id: &str, status: i64) -> String {
    line(
        &json!({"method": "POST", "path": "/api/v1/chat/completions", "decision": "allow", "status": status,
        "generation": id, "outcome": if status == 200 { "complete" } else { "error" },
        "usage": {"prompt_tokens": 120, "completion_tokens": 30, "cost": 0}}),
    )
}

/// The relay: it reads the key, says it started, logs `log` and runs until it is stopped. Without `late`, it never
/// drains: the engine kills it.
fn relay_draining(log: &[String], late: Option<&[String]>) -> Transcript {
    let mut transcript = Transcript::new(0)
        .input()
        .stdout(&line(&json!({"event": "start", "listen": ":8080"})));
    for entry in log {
        transcript = transcript.stdout(entry);
    }
    if let Some(late) = late {
        for entry in late {
            transcript = transcript.on_stop(entry);
        }
        transcript = transcript.on_stop(&line(&json!({"event": "drained"})));
    }
    transcript.held()
}

/// The relay: it logs `log`, and when it is stopped says it drained.
fn relay(log: &[String]) -> Transcript {
    relay_draining(log, Some(&[]))
}

fn reply(id: i64, result: &Value) -> String {
    line(&json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

fn session(models: &[&str], current: &str) -> Value {
    let options: Vec<Value> = models.iter().map(|m| json!({"value": m, "name": m})).collect();
    json!({"sessionId": "ses_5eed", "configOptions": [{"id": "model", "category": "model", "currentValue": current,
        "options": options}]})
}

fn chunk(text: &str) -> String {
    line(
        &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "ses_5eed",
        "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}}}}),
    )
}

/// OpenCode over ACP: it answers initialize and session/new, then `turn` after reading the prompt.
fn agent(session: &Value, turn: &[String]) -> Transcript {
    let mut transcript = Transcript::new(0)
        .input()
        .stdout(&reply(0, &json!({"protocolVersion": 1})))
        .input()
        .stdout(&reply(1, session))
        .input();
    for message in turn {
        transcript = transcript.stdout(message);
    }
    transcript
}

fn pinned() -> String {
    format!("wordperch/{MODEL}")
}

fn answer() -> Vec<String> {
    let text = json!({"meaning": "Elinor goes early, as the letter told her to.", "evidence": "walked to the harbour at dawn"})
        .to_string();
    let (first, rest) = text.split_at(20);
    vec![chunk(first), chunk(rest), reply(2, &json!({"stopReason": "end_turn"}))]
}

fn explain() -> TaskRequest {
    TaskRequest::new("ann", "explain", vec![PASSAGE.into()])
}

#[tokio::test]
async fn a_task_runs_through_the_relay_and_settles_on_openrouters_record() {
    let world = world().await;
    let id = generation();
    world.engine.script(&self::id(RELAY), relay(&[completion(&id, 200)]));
    world
        .engine
        .script(&self::id(OPENCODE), agent(&session(&[&pinned()], &pinned()), &answer()));
    world
        .stand_in
        .queue("/generation", 200, &router::record(&id, MODEL, 120, 30, "0"));
    let references = Arc::new(Mutex::new(Vec::new()));
    let mut request = explain();
    let seen = Arc::clone(&references);
    request.on_reference = Arc::new(move |r: &str| seen.lock().unwrap().push(r.to_owned()));

    let result = world.provider().run(request).await.unwrap();
    assert!(
        matches!(result.draft, Draft::Explanation { ref evidence, .. } if evidence == "walked to the harbour at dawn")
    );
    assert_eq!(result.usage.reference.as_deref(), Some(id.as_str()));
    assert_eq!(*references.lock().unwrap(), std::slice::from_ref(&id));
    assert_eq!(world.outcomes(), ["completed"]);

    // The key reached the relay on its standard input, and only there.
    let inputs = world.relay_inputs();
    assert_eq!(inputs.len(), 1);
    assert_eq!(
        serde_json::from_slice::<Value>(&inputs[0].bytes).unwrap(),
        json!({"bearer": router::good()})
    );
    let created = world.engine.created();
    assert_eq!(created.len(), 2);
    for body in &created {
        assert!(
            !body.to_string().contains("sk-or-"),
            "a container's settings hold the key"
        );
    }
    let relay = &created[0];
    assert_eq!(relay["Entrypoint"], json!(["/relay"]));
    let command: Vec<&str> = relay["Cmd"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a.as_str().unwrap())
        .collect();
    assert_eq!(&command[..6], ["-listen", ":8080", "-key", "-", "-model", MODEL]);
    let body: Value = serde_json::from_str(command[7]).unwrap();
    assert_eq!(body["provider"]["only"], json!(["synthetic"]));
    assert!(body.get("messages").is_none());

    // OpenCode reaches only the relay, with the placeholder in place of a key.
    let agent = &created[1];
    assert_eq!(agent["Entrypoint"], json!([opencode::BINARY]));
    assert_eq!(agent["Cmd"], json!(["acp"]));
    let env: Vec<&str> = agent["Env"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e.as_str().unwrap())
        .collect();
    assert!(
        env.iter()
            .any(|e| e.starts_with("OPENCODE_CONFIG_CONTENT=") && e.contains(opencode::PLACEHOLDER))
    );
    assert!(env.iter().any(|e| e.contains("http://10.89.")));

    // ACP: initialize, a session in /work without MCP servers, and the one prompt holding the passage.
    let acp = world.acp();
    let methods: Vec<&str> = acp.iter().map(|m| m["method"].as_str().unwrap()).collect();
    assert_eq!(methods, ["initialize", "session/new", "session/prompt"]);
    assert_eq!(acp[1]["params"], json!({"cwd": "/work", "mcpServers": []}));
    assert!(
        acp[2]["params"]["prompt"][0]["text"]
            .as_str()
            .unwrap()
            .contains(PASSAGE)
    );
    assert!(!acp.iter().any(|m| m.to_string().contains("sk-or-")));
}

#[tokio::test]
async fn a_session_that_offers_another_model_is_stopped_before_the_prompt() {
    let world = world().await;
    world.engine.script(&id(RELAY), relay(&[]));
    let other = "wordperch/synthetic/other";
    world.engine.script(
        &id(OPENCODE),
        agent(&session(&[&pinned(), other], &pinned()), &answer()),
    );
    let failure = world.provider().run(explain()).await.unwrap_err();
    assert_eq!(failure.problem, Problem::OutcomeUnknown);
    let methods: Vec<String> = world
        .acp()
        .iter()
        .map(|m| m["method"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(methods, ["initialize", "session/new"]);
    assert_eq!(world.outcomes(), ["failed"]);
}

#[tokio::test]
async fn any_tool_call_stops_the_task() {
    let world = world().await;
    world.engine.script(&id(RELAY), relay(&[]));
    let tool = line(
        &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "ses_5eed",
        "update": {"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "read", "kind": "read"}}}),
    );
    let mut turn = vec![tool];
    turn.extend(answer());
    world
        .engine
        .script(&id(OPENCODE), agent(&session(&[&pinned()], &pinned()), &turn));
    let failure = world.provider().run(explain()).await.unwrap_err();
    assert_eq!(failure.problem, Problem::OutcomeUnknown);
    assert_eq!(failure.detail.as_deref(), Some("OpenCode used a tool"));
}

#[tokio::test]
async fn a_permission_request_is_refused_with_its_reject_option() {
    let world = world().await;
    world.engine.script(&id(RELAY), relay(&[]));
    let ask = line(
        &json!({"jsonrpc": "2.0", "id": 7, "method": "session/request_permission", "params": {
        "sessionId": "ses_5eed", "options": [{"optionId": "yes", "kind": "allow_once"}, {"optionId": "no", "kind": "reject_once"}]}}),
    );
    let transcript = agent(&session(&[&pinned()], &pinned()), &[ask]).input().held();
    world.engine.script(&id(OPENCODE), transcript);
    let failure = world.provider().run(explain()).await.unwrap_err();
    assert_eq!(failure.problem, Problem::OutcomeUnknown);
    let refusal = world.acp().into_iter().find(|m| m["id"] == json!(7)).unwrap();
    assert_eq!(
        refusal["result"]["outcome"],
        json!({"outcome": "selected", "optionId": "no"})
    );
}

#[tokio::test]
async fn openrouters_rate_limit_on_every_completion_is_quota() {
    let world = world().await;
    world
        .engine
        .script(&id(RELAY), relay(&[completion(&generation(), 429)]));
    let transcript = agent(&session(&[&pinned()], &pinned()), &[]).held();
    world.engine.script(&id(OPENCODE), transcript);
    let failure = world.provider().run(explain()).await.unwrap_err();
    assert_eq!(failure.problem, Problem::Quota);
    assert_eq!(world.outcomes(), ["failed"]);
}

#[tokio::test]
async fn a_second_completion_leaves_the_outcome_unknown() {
    let world = world().await;
    let id = generation();
    world
        .engine
        .script(&self::id(RELAY), relay(&[completion(&id, 200), completion(&id, 200)]));
    world
        .engine
        .script(&self::id(OPENCODE), agent(&session(&[&pinned()], &pinned()), &answer()));
    let failure = world.provider().run(explain()).await.unwrap_err();
    assert_eq!(failure.problem, Problem::OutcomeUnknown);
    assert!(
        world
            .stand_in
            .seen()
            .iter()
            .all(|s| !s.target.starts_with("/generation"))
    );
}

/// #270: the relay writes a completion's line just after OpenCode has its response, so OpenCode can answer before the
/// line of its second completion exists. Here that line comes only as the relay drains.
#[tokio::test]
async fn a_completion_logged_as_the_relay_drains_still_counts() {
    let world = world().await;
    let id = generation();
    let late = [completion(&id, 200)];
    world
        .engine
        .script(&self::id(RELAY), relay_draining(&[completion(&id, 200)], Some(&late)));
    world
        .engine
        .script(&self::id(OPENCODE), agent(&session(&[&pinned()], &pinned()), &answer()));
    world
        .stand_in
        .queue("/generation", 200, &router::record(&id, MODEL, 120, 30, "0"));
    let failure = world.provider().run(explain()).await.unwrap_err();
    assert_eq!(failure.problem, Problem::OutcomeUnknown);
    assert_eq!(failure.detail.as_deref(), Some("OpenCode sent 2 completions, not one"));
    // The relay was stopped, not killed: the engine's stop, with its grace period.
    let stops: Vec<String> = world
        .engine
        .requests()
        .iter()
        .filter(|r| r.line() == "POST /containers/c1/stop")
        .map(|r| r.target.clone())
        .collect();
    assert_eq!(stops, ["/containers/c1/stop?t=10"]);
    assert!(!world.engine.killed().contains(&"c1".to_owned()));
    assert_eq!(world.engine.containers(), 0);
}

/// A relay that doesn't drain in time is killed, and its log can't show every completion: never a receipt, and never
/// a rate limit on every completion.
#[tokio::test]
async fn a_relay_that_does_not_drain_leaves_the_outcome_unknown() {
    let world = world().await;
    let id = generation();
    world
        .engine
        .script(&self::id(RELAY), relay_draining(&[completion(&id, 200)], None));
    world
        .engine
        .script(&self::id(OPENCODE), agent(&session(&[&pinned()], &pinned()), &answer()));
    world
        .stand_in
        .queue("/generation", 200, &router::record(&id, MODEL, 120, 30, "0"));
    let failure = world.provider().run(explain()).await.unwrap_err();
    assert_eq!(failure.problem, Problem::OutcomeUnknown);
    assert_eq!(failure.detail.as_deref(), Some(opencode::relay::UNDRAINED));
    assert_eq!(world.engine.stopped(), ["c1"]);
    assert!(world.engine.killed().contains(&"c1".to_owned()));
    assert_eq!(world.outcomes(), ["failed"]);

    world
        .engine
        .script(&self::id(RELAY), relay_draining(&[completion(&id, 429)], None));
    let transcript = agent(&session(&[&pinned()], &pinned()), &[]).held();
    world.engine.script(&self::id(OPENCODE), transcript);
    let failure = world.provider().run(explain()).await.unwrap_err();
    assert_eq!(failure.problem, Problem::OutcomeUnknown);
    assert_eq!(world.engine.containers(), 0);
}

#[tokio::test]
async fn a_relay_that_never_starts_is_unavailable() {
    let world = world().await;
    world.engine.script(&id(RELAY), Transcript::new(1).input());
    let failure = world.provider().run(explain()).await.unwrap_err();
    assert_eq!(failure.problem, Problem::Unavailable);
    assert_eq!(world.created_agents(), 0);
}

#[tokio::test]
async fn nothing_starts_without_a_key_or_an_engine() {
    let world = world().await;
    world.keys.remove("ann").unwrap();
    assert_eq!(
        world.provider().run(explain()).await.unwrap_err().problem,
        Problem::SignedOut
    );
    assert_eq!(world.engine.created(), Vec::<Value>::new());

    let mut world = self::world().await;
    world.hosting.runtime = None;
    let failure = world.provider().run(explain()).await.unwrap_err();
    assert_eq!(failure.problem, Problem::Unavailable);
    assert!(failure.detail.unwrap().contains("OpenCode"));
    assert_eq!(world.outcomes(), ["refused"]);
}

#[tokio::test]
async fn a_dropped_task_removes_its_containers_and_is_recorded_as_stopped() {
    let world = world().await;
    world.engine.script(&id(RELAY), relay(&[]));
    world
        .engine
        .script(&id(OPENCODE), agent(&session(&[&pinned()], &pinned()), &[]).held());
    let provider = world.provider();
    let run = provider.run(explain());
    assert!(tokio::time::timeout(Duration::from_secs(2), run).await.is_err());
    for _ in 0..100 {
        if world.engine.containers() == 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(world.engine.containers(), 0);
    assert_eq!(world.outcomes(), ["stopped"]);
}

fn archive(entries: &[TarEntry]) -> Vec<u8> {
    let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    gzip.write_all(&tar::write(entries)).unwrap();
    gzip.finish().unwrap()
}

#[tokio::test]
async fn the_plan_waits_for_the_owners_archive_and_builds_the_image_from_it() {
    let world = world().await;
    let runtime = world.hosting.runtime.clone().unwrap();
    let folder = world.dir.path();
    let settings = |pairs: Vec<(&'static str, String)>| -> Env {
        Arc::new(move |name: &str| pairs.iter().find(|(k, _)| *k == name).map(|(_, v)| v.clone()))
    };
    let waiting = opencode::plan(&runtime, &settings(vec![])).unwrap();
    assert!(matches!(waiting.source, ProgramSource::Refused(ref why) if why == OPENCODE_WAITING));
    let archive_path = folder.join("opencode.tar.gz");
    let no_glibc = opencode::plan(
        &runtime,
        &settings(vec![("WORDPERCH_OPENCODE_ARCHIVE", archive_path.display().to_string())]),
    )
    .unwrap();
    assert!(matches!(no_glibc.source, ProgramSource::Refused(ref why) if why.contains("WORDPERCH_OPENCODE_GLIBC")));

    let glibc = folder.join("glibc");
    std::fs::create_dir_all(&glibc).unwrap();
    for library in [
        "ld-linux-x86-64.so.2",
        "libc.so.6",
        "libm.so.6",
        "libpthread.so.0",
        "libdl.so.2",
        "librt.so.1",
    ] {
        std::fs::write(glibc.join(library), b"synthetic library").unwrap();
    }
    let trust = folder.join("trust.crt");
    std::fs::write(&trust, b"synthetic trust store").unwrap();
    let plan = opencode::plan(
        &runtime,
        &settings(vec![
            ("WORDPERCH_OPENCODE_ARCHIVE", archive_path.display().to_string()),
            ("WORDPERCH_CLAUDE_GLIBC", glibc.display().to_string()),
            ("WORDPERCH_OPENCODE_TRUST_STORE", trust.display().to_string()),
        ]),
    )
    .unwrap();
    assert!(matches!(plan.source, ProgramSource::Local(ref path) if *path == archive_path));
    assert_eq!(plan.recipe.program, "opencode");

    let program = b"synthetic opencode".to_vec();
    let layout = (plan.layout)(&archive(&[
        TarEntry::new("opencode", Some(program.clone()), 0x1ed).unwrap()
    ]))
    .unwrap();
    assert_eq!(layout.entrypoint, [opencode::BINARY]);
    assert_eq!(layout.labels[opencode::LABEL], wordperch_agents::sha256(&program));
    let paths: Vec<&str> = layout.files.iter().map(|f| f.path.as_str()).collect();
    for path in [
        "opt/opencode/opencode",
        "lib64/ld-linux-x86-64.so.2",
        "lib/libc.so.6",
        "etc/ssl/certs/ca-certificates.crt",
        "etc/passwd",
        "tmp",
    ] {
        assert!(paths.contains(&path), "{path}");
    }
    // Anything but exactly one program is refused.
    let two = archive(&[
        TarEntry::new("opencode", Some(program.clone()), 0x1ed).unwrap(),
        TarEntry::new("extra", Some(program), 0x1ed).unwrap(),
    ]);
    assert!((plan.layout)(&two).is_err());

    // The check before an image goes live: OpenCode must report the recipe's version, with no network.
    world.engine.script(&id(OPENCODE), Transcript::new(0).stdout("2.5.1\n"));
    assert_eq!((plan.smoke)(id(OPENCODE)).await, Vec::<String>::new());
    let version = world.engine.created().pop().unwrap();
    assert_eq!(version["Cmd"], json!(["--version"]));
    world.engine.script(&id(OPENCODE), Transcript::new(0).stdout("2.4.0\n"));
    assert_eq!((plan.smoke)(id(OPENCODE)).await, ["OpenCode reported another version"]);
}

#[tokio::test]
async fn a_readers_key_answers_through_the_gate_once_they_accepted_the_free_terms() {
    use wordperch_intelligence::gate::{self, Gated};
    use wordperch_intelligence::providers::readers::ReaderProviders;
    use wordperch_intelligence::providers::{Identity, routes};
    use wordperch_intelligence::tasks::store::Tasks;

    let world = world().await;
    let (_dir, store) = support::store::store();
    let tasks = Tasks::new(store.clone());
    let readers = ReaderProviders::new(Arc::new(world.provider()), Identity::OpenRouter);
    let route = routes::open_router(support::store::entry("openrouter", readers), MODEL.into());
    let gated = Gated {
        tasks: &tasks,
        current: None,
        link: None,
        library: &support::store::Open,
        runs: true,
    };
    let refused = gate::run_task(
        &gated,
        &route,
        support::store::call(&route, "explain", 0),
        explain(),
        false,
    )
    .await;
    assert!(matches!(
        refused,
        Err(wordperch_accounts::Error::Failure("openrouter_free_consent_required"))
    ));
    assert_eq!(world.created_agents(), 0, "nothing starts before the reader accepted");
    store
        .write(|tx| {
            tx.execute(
                "INSERT INTO ai_preference(principal_id,revision,settings) VALUES('ann',1,'{\"openRouterFreeAcceptedAt\":1797268100}')",
                [],
            )
            .map_err(wordperch_accounts::Error::from)
        })
        .unwrap();
    let id = generation();
    world.engine.script(&self::id(RELAY), relay(&[completion(&id, 200)]));
    world
        .engine
        .script(&self::id(OPENCODE), agent(&session(&[&pinned()], &pinned()), &answer()));
    world
        .stand_in
        .queue("/generation", 200, &router::record(&id, MODEL, 120, 30, "0"));
    let mut call = support::store::call(&route, "explain", 1);
    call.operation = Some("5eedd100-0000-4000-8000-0000000000a2".into());
    let result = gate::run_task(&gated, &route, call, explain(), false).await.unwrap();
    assert!(
        matches!(result.draft, Draft::Explanation { ref evidence, .. } if evidence == "walked to the harbour at dawn")
    );
    let task = tasks
        .get("ann", "5eedd100-0000-4000-8000-0000000000a2")
        .unwrap()
        .unwrap();
    let provider = task.provider.unwrap();
    assert_eq!(
        (
            provider.label.as_str(),
            provider.via.as_deref(),
            provider.account.as_deref(),
            provider.free
        ),
        ("Free · OpenRouter", Some("OpenCode"), Some("your key"), true)
    );
    let state: String = store
        .read(|db| {
            db.query_row(
                "SELECT state FROM ai_operation WHERE id='5eedd100-0000-4000-8000-0000000000a2'",
                [],
                |r| r.get(0),
            )
            .map_err(wordperch_accounts::Error::from)
        })
        .unwrap();
    assert_eq!(state, "completed");
    assert_eq!(world.outcomes(), ["completed"]);
}
