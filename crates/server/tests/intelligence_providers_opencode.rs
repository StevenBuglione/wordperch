#![expect(clippy::unwrap_used, reason = "tests stop at the first failure")]

mod support {
    pub(crate) mod keys;
    pub(crate) mod router;
    pub(crate) mod shelf;
    pub(crate) mod store;
    pub(crate) mod why;
}

mod opencode_harness {
    mod blank;
    mod image;
    mod refusals;
    mod relay;
}

use std::io::Write as _;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use wordperch_server::Domains;

use serde_json::{Value, json};
use support::keys::Keys;
use support::router::{self, MODEL, Router};
use wordperch_agents::discovery::{EngineSocket, EngineStatus};
use wordperch_agents::host::{Env, waiting};
use wordperch_agents::images::{ImageFacts, ProgramSource};
use wordperch_agents::runs::AgentRuns;
use wordperch_agents::runtime::{AgentRuntime, Installation};
use wordperch_agents::service::Engines;
use wordperch_agents::supervisor::ImageFn;
use wordperch_agents::tar::{self, TarEntry};
use wordperch_intelligence::providers::hosting::Hosting;
use wordperch_intelligence::providers::opencode::{self, OpenCodeProvider};
use wordperch_intelligence::providers::router::{
    ANY, Decimal, OpenRouter, ReaderKeys as _, Reconciliation, Retention, RouterRoute,
};
use wordperch_intelligence::providers::{AccountProvider, Draft, Problem, TaskRequest};
use wordperch_testkit::engine::{FakeEngine, Input, Transcript};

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
    let engine = FakeEngine::start(dir.path()).unwrap();
    let status = Engines::at(vec![EngineSocket::private(engine.socket())]).detect().await;
    assert!(matches!(status, EngineStatus::Ready { .. }), "{status:?}");
    let runtime = AgentRuntime::new(status, &[7u8; 32], &Installation::named("test").unwrap()).unwrap();
    engine.image(OPENCODE, json!({"dev.wordperch.harness": "opencode"}));
    engine.image(RELAY, json!({}));
    let runs = Arc::new(AgentRuns::default());
    let facts = ImageFacts {
        image: id(OPENCODE),
        program: "opencode".into(),
        version: wordperch_agents::recipes::bundled("opencode").unwrap().version.clone(),
        revision: "r".into(),
        sha256: "00".repeat(32),
        signed: None,
    };
    let harnesses = support::shelf::harnesses();
    harnesses.find("opencode").await.unwrap();
    let hosting = Hosting {
        desk: wordperch_intelligence::providers::desk::Desk::at(
            wordperch_testkit::turns::ADDRESS,
            wordperch_testkit::turns::OneTurn::shared(),
        ),
        runtime: Some(runtime),
        verified: Arc::new(move |_| {
            let facts = facts.clone();
            Box::pin(async move { Ok(facts) })
        }),
        proxy: Arc::new(|_| Box::pin(async { Ok("http://10.89.0.2:3128".to_owned()) })),
        prepare: Arc::new(|| Box::pin(async { Ok(id("wp/prepare:test")) })),
        runs: Arc::clone(&runs),
        harnesses,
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
        let openrouter = OpenRouter::new(Arc::<Keys>::clone(&self.keys), route, &self.stand_in.base, true)
            .reconciliation(reconciliation);
        OpenCodeProvider::new(openrouter, self.hosting.clone(), Arc::clone(&self.relay), None).seconds(10)
    }

    fn relay_inputs(&self) -> Vec<Input> {
        self.engine
            .inputs()
            .into_iter()
            .filter(|i| i.image == id(RELAY))
            .collect()
    }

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

    let acp = world.acp();
    let methods: Vec<&str> = acp.iter().map(|m| m["method"].as_str().unwrap()).collect();
    assert_eq!(methods, ["initialize", "session/new", "session/prompt"]);
    assert_eq!(
        acp[1]["params"],
        json!({"cwd": "/work", "mcpServers": [{"type": "http", "name": "wordperch",
            "url": "http://10.89.0.3:8090/mcp", "headers": [{"name": "Authorization", "value": "Bearer wpt_test"}]}]})
    );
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
async fn any_other_tool_stops_the_task() {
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
    assert_eq!(
        failure.detail.as_deref(),
        Some("OpenRouter's program used a tool that isn't WordPerch's")
    );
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
    assert_eq!(failure.detail.as_deref(), Some(wordperch_agents::host::NO_ENGINE));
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

#[tokio::test]
async fn a_readers_key_answers_through_the_gate_once_they_accepted_the_free_terms() {
    use wordperch_intelligence::gate::{self, Gated};
    use wordperch_intelligence::providers::readers::ReaderProviders;
    use wordperch_intelligence::providers::routes;
    use wordperch_intelligence::tasks::store::Tasks;

    let world = world().await;
    let (_dir, store) = support::store::store();
    let tasks = Tasks::new(Arc::clone(&store));
    let readers = ReaderProviders::new(Arc::new(world.provider()));
    let route = routes::open_router(support::store::entry("openrouter", readers), MODEL.into());
    let gated = Gated {
        tasks: &tasks,
        current: None,
        link: None,
        library: &support::store::Open,
        runs: true,
    };
    let refused = gate::run_task::<Domains>(
        &gated,
        &route,
        support::store::call(&route, "explain", 0),
        explain(),
        false,
    )
    .await;
    assert!(matches!(
        refused,
        Err(wordperch_store::Error::Failure("openrouter_free_consent_required"))
    ));
    assert_eq!(world.created_agents(), 0, "nothing starts before the reader accepted");
    store
        .write(|tx| {
            tx.execute(
                "INSERT INTO ai_preference(principal_id,revision,settings) VALUES('ann',1,'{\"openRouterFreeAcceptedAt\":1797268100}')",
                [],
            )
            .map_err(wordperch_store::Error::from)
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
    let result = gate::run_task::<Domains>(&gated, &route, call, explain(), false)
        .await
        .unwrap();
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
        ("Free · OpenRouter", None, Some("your key"), true)
    );
    let state: String = store
        .read(|db| {
            db.query_row(
                "SELECT state FROM ai_operation WHERE id='5eedd100-0000-4000-8000-0000000000a2'",
                [],
                |r| r.get(0),
            )
            .map_err(wordperch_store::Error::from)
        })
        .unwrap();
    assert_eq!(state, "completed");
    assert_eq!(world.outcomes(), ["completed"]);
}
