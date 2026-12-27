#![expect(clippy::unwrap_used, reason = "tests stop at the first failure")]

mod support {
    pub(crate) mod shelf;
    pub(crate) mod store;
    pub(crate) mod why;
}

mod codex_harness {
    mod image;
    mod leaving;
    mod refusals;
    mod runs;
    mod sign_in;
    mod thinking;
}

use std::io::Write as _;
use std::sync::Arc;
use std::time::Duration;
use wordperch_server::Domains;

use rusqlite::Connection;
use serde_json::{Value, json};
use sha2::Digest as _;
use wordperch_agents::discovery::{EngineSocket, EngineStatus};
use wordperch_agents::images::ImageFacts;
use wordperch_agents::runs::AgentRuns;
use wordperch_agents::runtime::{AgentRuntime, Installation};
use wordperch_agents::service::Engines;
use wordperch_agents::tar::{self, TarEntry};
use wordperch_providers::codex::{
    self, CodexProvider, Times, Vault, account, compact, device_prompt, passage_answer, refusal, setting_off,
};
use wordperch_providers::hosting::Hosting;
use wordperch_providers::readers::ReaderProviders;
use wordperch_providers::{
    AccountProvider, AccountStatus, Disconnection, Draft, Failure, Problem, Surface, TaskRequest,
};
use wordperch_store::{DATABASE_FILE, Store, migrations};
use wordperch_testkit::engine::{FakeEngine, Transcript};

const PASSAGE: &str = "Elinor walked to the harbour at dawn because the letter asked her to come alone.";
const AUTH_FILE: &str = "/profile/auth.json";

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

fn auth(account: &str, generation: u32) -> Vec<u8> {
    let token = |kind: &str| format!("{kind}-{}-{generation}", "5e".repeat(8));
    json!({"OPENAI_API_KEY": null, "tokens": {"id_token": token("synthetic-id"), "access_token": token("synthetic-access"),
        "refresh_token": token("synthetic-refresh"), "account_id": account}, "last_refresh": "2026-01-01T00:00:00Z"})
    .to_string()
    .into_bytes()
}

fn secrets() -> [String; 2] {
    [
        format!("synthetic-access-{}", "5e".repeat(8)),
        format!("synthetic-refresh-{}", "5e".repeat(8)),
    ]
}

struct World {
    dir: tempfile::TempDir,
    engine: FakeEngine,
    store: Arc<Store>,
    vault: Vault,
    runs: Arc<AgentRuns>,
    hosting: Hosting,
    image: String,
}

fn database(dir: &std::path::Path) -> Arc<Store> {
    let path = dir.join(DATABASE_FILE);
    let db = Connection::open(&path).unwrap();
    db.execute_batch(
        "CREATE TABLE flyway_schema_history(installed_rank INT PRIMARY KEY, version TEXT, success BOOLEAN NOT NULL);",
    )
    .unwrap();
    for migration in migrations() {
        if migration.transactional {
            db.execute_batch(&format!("BEGIN;\n{}\nCOMMIT;", migration.sql))
                .unwrap();
        } else {
            db.execute_batch(migration.sql).unwrap();
        }
    }
    db.execute_batch(
        "INSERT INTO library_connection(id, generation, base_url) VALUES('c1', 1, 'http://kavita.test');
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('ann','c1',1,'Ann',x'01',1);
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('bob','c1',2,'Bob',x'01',1);",
    )
    .unwrap();
    drop(db);
    Arc::new(Store::open(&path).unwrap())
}

async fn world() -> World {
    let dir = tempfile::tempdir().unwrap();
    let engine = FakeEngine::start(dir.path()).unwrap();
    let status = Engines::at(vec![EngineSocket::private(engine.socket())]).detect().await;
    assert!(matches!(status, EngineStatus::Ready { .. }), "{status:?}");
    let runtime = AgentRuntime::new(status, &[7u8; 32], &Installation::named("test").unwrap()).unwrap();
    engine.image("wp/codex:test", json!({"dev.wordperch.harness": "codex"}));
    engine.image("wp/prepare:test", json!({}));
    let (image, prepare) = (id("wp/codex:test"), id("wp/prepare:test"));
    let store = database(dir.path());
    let aead = Arc::new(wordperch_crypto::tink::Keyset::generate().unwrap().aead().unwrap());
    let vault = Vault::new(
        Arc::clone(&store),
        Arc::new(move || Some(Arc::clone(&aead))),
        wordperch_providers::keys::Keys::of::<wordperch_accounts::Accounts>(),
        wordperch_providers::settings::Settings::of::<wordperch_intelligence::Intelligence>(),
    );
    let runs = Arc::new(AgentRuns::default());
    let facts = ImageFacts {
        image: image.clone(),
        program: "codex".into(),
        version: wordperch_agents::recipes::bundled("codex").unwrap().version.clone(),
        revision: "r".into(),
        sha256: "00".repeat(32),
        signed: None,
    };
    let harnesses = support::shelf::harnesses();
    harnesses.find("codex").await.unwrap();
    let hosting = Hosting {
        desk: wordperch_providers::desk::Desk::at(
            wordperch_testkit::turns::ADDRESS,
            wordperch_testkit::turns::OneTurn::shared(),
        ),
        runtime: Some(runtime),
        verified: Arc::new(move |_| {
            let facts = facts.clone();
            Box::pin(async move { Ok(facts) })
        }),
        proxy: Arc::new(|_| Box::pin(async { Ok("http://10.89.0.2:3128".to_owned()) })),
        prepare: Arc::new(move || {
            let prepare = prepare.clone();
            Box::pin(async move { Ok(prepare) })
        }),
        runs: Arc::clone(&runs),
        harnesses,
    };
    World {
        dir,
        engine,
        store,
        vault,
        runs,
        hosting,
        image,
    }
}

fn quick() -> Times {
    Times {
        prompt: Duration::from_secs(5),
        sign_in: Duration::from_secs(5),
        run: Duration::from_secs(5),
        disconnect: Duration::from_secs(2),
        unused: Duration::from_secs(30),
    }
}

impl World {
    fn provider(&self, times: Times) -> CodexProvider {
        CodexProvider::new(self.hosting.clone(), self.vault.clone(), None, times)
    }

    async fn link(&self, auth: &[u8]) {
        self.vault
            .link("ann", zeroize::Zeroizing::new(compact(auth).unwrap()))
            .await
            .unwrap();
    }

    async fn stored(&self) -> String {
        self.vault.reveal("ann").await.unwrap().to_string()
    }

    fn credentials(&self) -> Vec<String> {
        self.runs
            .last("codex")
            .into_iter()
            .filter(|r| r.kind == "credentials")
            .map(|r| r.outcome)
            .collect()
    }
}

fn login(code: &str) -> Transcript {
    Transcript::new(0)
        .stdout("Welcome to Codex\n")
        .stderr("\u{1b}[1mFollow these steps to sign in with ChatGPT using device code authorization:\u{1b}[0m\n")
        .stderr(
            "1. Open this link in your browser and sign in to your account\n   https://auth.openai.com/codex/device\n",
        )
        .stderr(&format!(
            "2. Enter this one-time code (expires in 15 minutes)\n   {code}\n"
        ))
}

fn events(message: &str) -> String {
    [
        json!({"type": "thread.started", "thread_id": "th_5eedc000-1"}),
        json!({"type": "turn.started"}),
        json!({"type": "item.completed", "item": {"id": "i0", "type": "reasoning", "text": "Reading the excerpt"}}),
        json!({"type": "item.completed", "item": {"id": "i1", "type": "agent_message", "text": message}}),
        json!({"type": "turn.completed", "usage": {"input_tokens": 120, "cached_input_tokens": 0, "output_tokens": 30}}),
    ]
    .iter()
    .fold(String::new(), |mut out, e| {
        out.push_str(&e.to_string());
        out.push('\n');
        out
    })
}

fn grounded() -> String {
    json!({"meaning": "Elinor goes to the harbour early, as the letter told her to.", "evidence": "walked to the harbour at dawn"})
        .to_string()
}

fn explain(reader: &str) -> TaskRequest {
    TaskRequest::new(reader, "explain", vec![PASSAGE.to_owned()])
}

async fn eventually(mut check: impl FnMut() -> bool) {
    let mut held = check();
    for _ in 1..400 {
        if held {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
        held = check();
    }
    assert!(held, "the condition never held");
}

#[test]
fn the_device_prompt_is_read_only_from_openai_hosts() {
    let printed = "Open https://evil.example/codex then \u{1b}[94mhttps://auth.openai.com/codex/device\u{1b}[0m.\n\
                   Code: ABCD-12EF (xABCD-1234 is not one)";
    let prompt = device_prompt(printed).unwrap();
    assert_eq!(prompt.url, "https://auth.openai.com/codex/device");
    assert_eq!(prompt.host(), "auth.openai.com");
    assert_eq!(prompt.code, "ABCD-12EF");
    assert_eq!(format!("{prompt:?}"), "DevicePrompt(redacted)");
    assert!(device_prompt("https://auth.openai.com/codex/device and no code yet").is_none());
    assert!(device_prompt("https://chatgpt.com.example.org/x WXYZ-1234").is_none());
    assert!(setting_off(
        "Error: device code authorization is not enabled for this workspace"
    ));
    assert!(setting_off("Please enable device code login in settings"));
    assert!(!setting_off("Successfully logged in"));
}

#[test]
fn sign_in_files_are_checked_and_compacted() {
    let good = auth("acct-1", 1);
    assert_eq!(refusal(&good), None);
    assert_eq!(account(&good).as_deref(), Some("acct-1"));
    let pretty = serde_json::to_vec_pretty(&serde_json::from_slice::<Value>(&good).unwrap()).unwrap();
    assert_eq!(compact(&pretty), compact(&good));
    assert_eq!(
        refusal(br#"{"OPENAI_API_KEY": "k", "tokens": {}}"#),
        Some("the sign-in holds an API key, not a ChatGPT sign-in")
    );
    assert_eq!(refusal(b"[1]"), Some("the sign-in file is not a JSON object"));
    assert_eq!(
        refusal(br#"{"tokens": {"access_token": "a"}}"#),
        Some("the sign-in has no refresh_token")
    );
    assert_eq!(
        refusal(&vec![b' '; 8193]),
        Some("the sign-in file is larger than the vault keeps")
    );
    assert_eq!(compact(b"{}"), None);
}

#[test]
fn an_answer_must_quote_the_passage() {
    let read = passage_answer(&grounded(), PASSAGE).unwrap();
    assert_eq!(read.evidence, "walked to the harbour at dawn");
    let quoted = json!({"meaning": "Elinor goes to the harbour early, as the letter told her.", "evidence": "rode to the harbour"});
    assert_eq!(passage_answer(&quoted.to_string(), PASSAGE), None);
}

#[test]
fn the_process_boundary_is_fixed() {
    assert_eq!(
        codex::schema(),
        r#"{"type":"object","properties":{"meaning":{"type":"string"},"evidence":{"type":"string"}},"required":["meaning","evidence"],"additionalProperties":false}"#
    );
    assert_eq!(codex::environment()["CODEX_HOME"], "/profile");
}

#[tokio::test]
async fn explain_runs_once_and_keeps_the_models_codex_listed() {
    let world = world().await;
    world.link(&auth("acct-1", 1)).await;
    let provider = world.provider(quick());
    world
        .engine
        .queue(&world.image, Transcript::new(0).input().stdout(&events(&grounded())));
    let cache = json!({"models": [{"slug": "gpt-first", "display_name": "First", "visibility": "list"}]});
    world
        .engine
        .file("/profile/models_cache.json", cache.to_string().as_bytes());
    let result = provider.run(explain("ann")).await.unwrap();
    assert!(
        matches!(&result.draft, Draft::Explanation { evidence, .. } if evidence == "walked to the harbour at dawn")
    );
    assert_eq!(result.usage.model, None);
    assert_eq!(result.usage.reference.as_deref(), Some("th_5eedc000-1"));
    assert_eq!(
        (result.usage.input_units, result.usage.output_units),
        (Some(120), Some(30))
    );
    let sent = world.engine.inputs();
    assert_eq!(sent.len(), 1);
    assert_eq!(
        String::from_utf8_lossy(&sent[0].bytes),
        format!("{}\n", codex::INSTRUCTIONS)
    );
    assert!(
        !sent[0].command.iter().any(|a| a.contains("harbour")),
        "the passage never goes on the command line"
    );
    assert_eq!(
        provider.models("ann"),
        [
            ("Codex".into(), "ChatGPT's choice".into()),
            ("gpt-first".into(), "First".into())
        ]
    );
    assert!(
        world.credentials().is_empty(),
        "an unchanged sign-in is not written back"
    );
    let mut picked = explain("ann");
    picked.model = Some("gpt-other".into());
    assert_eq!(provider.run(picked).await.unwrap_err().problem, Problem::Unsupported);
    let mut listed = explain("ann");
    listed.model = Some("gpt-first".into());
    world
        .engine
        .queue(&world.image, Transcript::new(0).stdout(&events(&grounded())));
    assert_eq!(
        provider.run(listed).await.unwrap().usage.model.as_deref(),
        Some("gpt-first")
    );
    let last = world.engine.created().last().cloned().unwrap();
    let ran = world
        .engine
        .created()
        .iter()
        .rev()
        .find(|c| c["Cmd"][0] == "exec")
        .cloned()
        .unwrap();
    assert!(ran["Cmd"].to_string().contains("\"-m\",\"gpt-first\""), "{last}");
    let mut unknown = explain("ann");
    unknown.task = "translate".into();
    assert_eq!(provider.run(unknown).await.unwrap_err().problem, Problem::Unsupported);
    eventually(|| world.engine.volumes().is_empty()).await;
}

#[tokio::test]
async fn the_programs_own_models_are_listed_before_anyone_runs_it() {
    let world = world().await;
    world.link(&auth("acct-1", 1)).await;
    let provider = world.provider(quick());
    assert_eq!(
        provider.models("ann").len(),
        1,
        "only the program's own choice is known"
    );
    let bundled = json!({"models": [
        {"slug": "gpt-main", "display_name": "GPT Main", "visibility": "list"},
        {"slug": "gpt-hidden", "display_name": "Hidden", "visibility": "hide"},
    ]});
    world
        .engine
        .queue(&world.image, Transcript::new(0).stdout(&bundled.to_string()));
    provider.learn_models().await;
    let listed = [
        ("Codex".into(), "ChatGPT's choice".into()),
        ("gpt-main".into(), "GPT Main".into()),
    ];
    assert_eq!(provider.models("ann"), listed);
    let ran = world.engine.created().last().cloned().unwrap();
    assert_eq!(ran["Cmd"], json!(["debug", "models", "--bundled"]));
    let asked = world.engine.created().len();
    provider.learn_models().await;
    assert_eq!(world.engine.created().len(), asked, "one image is asked once");
    world
        .engine
        .queue(&world.image, Transcript::new(0).stdout(&events(&grounded())));
    let mut picked = explain("ann");
    picked.model = Some("gpt-main".into());
    assert_eq!(
        provider.run(picked).await.unwrap().usage.model.as_deref(),
        Some("gpt-main")
    );
    eventually(|| world.engine.volumes().is_empty()).await;
}

#[tokio::test]
async fn only_the_operator_reaches_codex_through_reader_providers() {
    let world = world().await;
    let provider: Arc<dyn AccountProvider> = Arc::new(world.provider(quick()));
    let readers = ReaderProviders::new(provider).operator(Arc::new(|reader: &str| reader == "ann"));
    let refused = readers.begin("bob", Surface::Phone).await.unwrap_err();
    assert!(matches!(
        refused,
        wordperch_store::Error::Failure("codex_operator_only")
    ));
    assert!(matches!(
        readers.handoff("bob", Surface::Tv),
        Err(wordperch_store::Error::Failure("codex_operator_only"))
    ));
    world.engine.queue(&world.image, login("WXYZ-5EED").held());
    let pending = readers.begin("ann", Surface::Phone).await.unwrap();
    assert_eq!(pending.user_code.as_deref(), Some("WXYZ-5EED"));
    assert_eq!(readers.progress("ann", &pending.id), "waiting");
    readers.cancel_sign_in("ann", &pending.id);
    eventually(|| world.engine.containers() == 0).await;
}

#[tokio::test]
async fn without_an_engine_every_step_is_refused_with_the_reason() {
    let world = world().await;
    let hosting = Hosting {
        runtime: None,
        ..world.hosting.clone()
    };
    let provider = CodexProvider::new(hosting, world.vault.clone(), None, quick());
    let refused = provider.begin_sign_in("ann").await.err().unwrap();
    assert_eq!(refused.problem, Problem::Unavailable);
    assert_eq!(refused.detail.as_deref(), Some(wordperch_agents::host::NO_ENGINE));
    let run = &world.runs.last("codex")[0];
    assert_eq!((run.kind.as_str(), run.outcome.as_str()), ("other", "refused"));
}

#[tokio::test]
async fn no_credential_reaches_a_failure_a_debug_line_or_the_run_log() {
    let world = world().await;
    world.link(&auth("acct-1", 1)).await;
    let provider = world.provider(quick());
    let mut seen = Vec::new();
    world.engine.queue(&world.image, login("WXYZ-5EED"));
    world.engine.file(AUTH_FILE, &auth("acct-1", 1));
    let sign_in = provider.begin_sign_in("ann").await.unwrap();
    seen.push(format!("{:?}", sign_in.submit(String::new()).await));
    for stream in [
        String::from("garbage"),
        events("not json at all, but long enough to read"),
    ] {
        world.engine.queue(&world.image, Transcript::new(0).stdout(&stream));
        seen.push(format!("{:?}", provider.run(explain("ann")).await));
    }
    world.engine.file(AUTH_FILE, &auth("acct-other", 1));
    world
        .engine
        .queue(&world.image, Transcript::new(0).stdout(&events(&grounded())));
    seen.push(format!("{:?}", provider.run(explain("ann")).await));
    seen.push(format!("{provider:?} {:?}", world.vault));
    seen.extend(world.runs.last("codex").into_iter().map(|r| format!("{r:?}")));
    let all = seen.join("\n");
    for secret in secrets() {
        assert!(!all.contains(&secret), "a credential leaked: {all}");
    }
    assert!(!all.contains("acct-other") && !all.contains("WXYZ-5EED"));
}

#[tokio::test]
async fn the_operators_plan_explains_through_the_gate_and_lists_its_models() {
    use wordperch_intelligence::gate::{self, Gated};
    use wordperch_intelligence::tasks::store::Tasks;
    use wordperch_providers::routes;
    use wordperch_providers::task::StudyItem;

    let world = world().await;
    world.link(&auth("acct-1", 1)).await;
    world
        .store
        .write(|tx| {
            tx.execute("INSERT INTO library_series(id) VALUES('b1')", [])
                .map_err(wordperch_store::Error::from)
        })
        .unwrap();
    let provider = world.provider(quick());
    let readers = ReaderProviders::new(Arc::new(provider.clone())).operator(Arc::new(|r| r == "ann"));
    let route = routes::codex(support::store::entry("codex", readers), &provider);
    assert!(route.models("ann").is_empty(), "nothing is listed before Codex has run");
    world
        .engine
        .queue(&world.image, Transcript::new(0).input().stdout(&events(&grounded())));
    let cache = json!({"models": [{"slug": "gpt-first", "display_name": "First", "visibility": "list"}]});
    world
        .engine
        .file("/profile/models_cache.json", cache.to_string().as_bytes());
    let tasks = Tasks::new(Arc::clone(&world.store));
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
    assert!(
        matches!(&result.draft, Draft::StudySet(items) if items[..] == [StudyItem {
            passage: 0,
            kind: "Meaning".into(),
            point: "Elinor goes to the harbour early, as the letter told her to.".into(),
            prompt: String::new(),
            quote: "walked to the harbour at dawn".into(),
        }])
    );
    assert_eq!(support::store::receipt(&world.store).as_deref(), Some("completed"));
    let listed: Vec<(String, String)> = route.models("ann").into_iter().map(|m| (m.id, m.label)).collect();
    assert_eq!(
        listed,
        [
            ("Codex".into(), routes::CODEX_DEFAULT_LABEL.into()),
            ("gpt-first".into(), "First".into())
        ]
    );
    assert!(
        route.accepts("ann", "gpt-first") && !route.accepts("ann", "gpt-other") && !route.accepts("bob", "gpt-first")
    );
    eventually(|| world.engine.volumes().is_empty()).await;
}
