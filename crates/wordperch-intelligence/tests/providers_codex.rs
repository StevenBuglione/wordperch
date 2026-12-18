//! The Codex provider (Kotlin `CodexProviderTest`, `CodexTest`) on the testkit's fake engine and the real schema: no
//! program runs, no engine or `OpenAI` host is contacted, and every sign-in is synthetic. Containers replay scripted
//! transcripts; the files Codex would leave in a volume are served from the fake engine's archive.

#![allow(clippy::unwrap_used, reason = "tests stop at the first failure")]

mod support {
    pub(crate) mod store;
}

use std::io::Write as _;
use std::sync::Arc;
use std::time::Duration;

use rusqlite::Connection;
use serde_json::{Value, json};
use sha2::Digest as _;
use wordperch_agents::discovery::{self, EngineStatus};
use wordperch_agents::images::ImageFacts;
use wordperch_agents::runs::AgentRuns;
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::tar::{self, TarEntry};
use wordperch_intelligence::providers::codex::{
    self, CodexProblem, CodexProvider, Times, Vault, account, answer, compact, device_prompt, explain_arguments,
    models, refusal, setting_off,
};
use wordperch_intelligence::providers::hosting::Hosting;
use wordperch_intelligence::providers::readers::ReaderProviders;
use wordperch_intelligence::providers::{
    AccountProvider, AccountStatus, Disconnection, Draft, Failure, Identity, Problem, Surface, TaskRequest,
};
use wordperch_store::{DATABASE_FILE, Store, migrations};
use wordperch_testkit::engine::{FakeEngine, Kind, Transcript};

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

/// A synthetic sign-in in Codex's shape. No piece of it is a real token.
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
    _dir: tempfile::TempDir,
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
    let engine = FakeEngine::start(Kind::Podman, dir.path()).unwrap();
    let places = discovery::candidates(Some(dir.path()))[..2].to_vec();
    let status = discovery::detect(&places, false, discovery::current_uid()).await;
    assert!(matches!(status, EngineStatus::Ready { .. }), "{status:?}");
    let runtime = AgentRuntime::new(status, &[7u8; 32]).unwrap();
    engine.image("wp/codex:test", json!({"dev.wordperch.harness": "codex"}));
    engine.image("wp/prepare:test", json!({}));
    let (image, prepare) = (id("wp/codex:test"), id("wp/prepare:test"));
    let store = database(dir.path());
    let aead = Arc::new(wordperch_crypto::tink::Keyset::generate().unwrap().aead().unwrap());
    let vault = Vault::new(Arc::clone(&store), Arc::new(move || Some(Arc::clone(&aead))));
    let runs = Arc::new(AgentRuns::default());
    let facts = ImageFacts {
        image: image.clone(),
        program: "codex".into(),
        version: codex::VERSION.into(),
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
        prepare: Arc::new(move || {
            let prepare = prepare.clone();
            Box::pin(async move { Ok(prepare) })
        }),
        runs: Arc::clone(&runs),
    };
    World {
        _dir: dir,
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
    for _ in 0..400 {
        if check() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the condition never held");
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
fn the_event_stream_gives_one_grounded_answer() {
    let read = answer(&events(&grounded()), PASSAGE).unwrap();
    assert_eq!(read.answer.evidence, "walked to the harbour at dawn");
    assert_eq!(read.thread.as_deref(), Some("th_5eedc000-1"));
    assert_eq!((read.input_tokens, read.output_tokens), (Some(120), Some(30)));
    let failed = |stream: &str| answer(stream, PASSAGE).unwrap_err().problem;
    let tool = json!({"type": "item.started", "item": {"type": "command_execution", "command": "ls"}}).to_string();
    assert_eq!(failed(&tool), CodexProblem::Tool);
    let refused = json!({"type": "turn.failed", "error": {"message": "401 Unauthorized: refresh token expired"}});
    assert_eq!(failed(&refused.to_string()), CodexProblem::SignedOut);
    let limit = json!({"type": "error", "message": "You've hit your usage limit"});
    assert_eq!(failed(&limit.to_string()), CodexProblem::Account);
    assert_eq!(failed("not json"), CodexProblem::Failed);
    assert_eq!(failed(r#"{"type": "session.created"}"#), CodexProblem::Failed);
    let quoted = json!({"meaning": "Elinor goes to the harbour early, as the letter told her.", "evidence": "rode to the harbour"});
    assert_eq!(failed(&events(&quoted.to_string())), CodexProblem::Evidence);
    let unfinished = events(&grounded()).lines().take(4).collect::<Vec<_>>().join("\n");
    assert_eq!(failed(&unfinished), CodexProblem::Failed);
}

#[test]
fn the_model_list_keeps_codexs_own_order() {
    let cache = json!({"fetched_at": "2026-01-01T00:00:00Z", "models": [
        {"slug": "gpt-late", "display_name": "Late", "visibility": "list", "priority": 9},
        {"slug": "gpt-hidden", "visibility": "hide", "priority": 0},
        {"slug": "gpt-first", "display_name": "First", "description": "Fast", "visibility": "list", "priority": 1,
         "context_window": 272_000, "supported_reasoning_levels": [{"effort": "low"}], "input_modalities": ["text", "image"]},
        {"slug": "gpt-late", "display_name": "Again", "visibility": "list", "priority": 10},
        {"slug": "bad slug", "visibility": "list"}
    ]});
    let listed = models(cache.to_string().as_bytes());
    let slugs: Vec<&str> = listed.iter().map(|m| m.slug.as_str()).collect();
    assert_eq!(slugs, ["gpt-first", "gpt-late"]);
    assert!(listed[0].reasoning && listed[0].vision);
    assert_eq!(listed[0].context, Some(272_000));
    assert_eq!(listed[1].label, "Late");
    assert_eq!(models(b"not json").len(), 0);
}

#[test]
fn the_process_boundary_is_fixed() {
    let arguments = explain_arguments(Some("gpt-first")).unwrap();
    assert_eq!(arguments.first().map(String::as_str), Some("exec"));
    assert_eq!(arguments.last().map(String::as_str), Some("-"));
    assert!(arguments.windows(2).any(|w| w == ["-m", "gpt-first"]));
    assert!(arguments.contains(&"features.shell_tool=false".to_owned()));
    assert!(explain_arguments(Some("--yolo")).is_err());
    assert_eq!(
        codex::schema(),
        r#"{"type":"object","properties":{"meaning":{"type":"string"},"evidence":{"type":"string"}},"required":["meaning","evidence"],"additionalProperties":false}"#
    );
    assert_eq!(codex::environment()["CODEX_HOME"], "/profile");
}

fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
    let entries: Vec<TarEntry> = files
        .iter()
        .map(|(path, bytes)| TarEntry::new(path, Some(bytes.to_vec()), 0o755).unwrap())
        .collect();
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    gz.write_all(&tar::write(&entries)).unwrap();
    gz.finish().unwrap()
}

#[test]
fn the_image_holds_the_unmodified_program() {
    let program: &[u8] = b"\x7fELF synthetic codex";
    assert_eq!(
        codex::unpack(&archive(&[("codex-x86_64-unknown-linux-musl", program)])).unwrap(),
        program
    );
    assert!(codex::unpack(&archive(&[("codex", program), ("extra", b"x")])).is_err());
    assert!(codex::unpack(&archive(&[("other", program)])).is_err());
    assert!(codex::unpack(b"not gzip").is_err());
    let dir = tempfile::tempdir().unwrap();
    let trust = dir.path().join("ca.crt");
    std::fs::write(&trust, b"synthetic roots").unwrap();
    let layout = codex::archive_layout(trust)(&archive(&[("codex", program)])).unwrap();
    assert_eq!(layout.entrypoint, [codex::BINARY]);
    assert_eq!(layout.labels[codex::LABEL], hex(&sha2::Sha256::digest(program)));
    let paths: Vec<&str> = layout.files.iter().map(|f| f.path.as_str()).collect();
    assert!(paths.contains(&"opt/codex/codex") && paths.contains(&"opt/codex/explain.schema.json"));
}

#[tokio::test]
async fn the_plan_waits_for_the_archive_and_checks_the_version() {
    let world = world().await;
    let runtime = world.hosting.runtime.clone().unwrap();
    let hosting = wordperch_agents::host::Hosting {
        prepare: Arc::clone(&world.hosting.prepare),
        proxy: Arc::clone(&world.hosting.proxy),
    };
    let none: wordperch_agents::host::Env = Arc::new(|_| None);
    let waiting = codex::plan(&runtime, &none, &hosting).unwrap();
    assert_eq!(
        (waiting.smoke)(world.image.clone()).await,
        [wordperch_agents::host::CODEX_WAITING]
    );
    let placed: wordperch_agents::host::Env =
        Arc::new(|name| (name == "WORDPERCH_CODEX_ARCHIVE").then(|| "/srv/codex.tar.gz".to_owned()));
    let plan = codex::plan(&runtime, &placed, &hosting).unwrap();
    assert!(matches!(plan.source, wordperch_agents::images::ProgramSource::Local(_)));
    world
        .engine
        .queue(&world.image, Transcript::new(0).stdout("codex-cli 0.177.4\n"));
    assert_eq!((plan.smoke)(world.image.clone()).await.len(), 0);
    world
        .engine
        .queue(&world.image, Transcript::new(0).stdout("codex-cli 0.1.0\n"));
    assert_eq!(
        (plan.smoke)(world.image.clone()).await,
        ["Codex reported another version"]
    );
    assert!(world.engine.volumes().is_empty(), "the scratch volumes are removed");
}

#[tokio::test]
async fn a_device_sign_in_connects_the_reader() {
    let world = world().await;
    let provider = world.provider(quick());
    world.engine.queue(&world.image, login("WXYZ-5EED"));
    world.engine.file(AUTH_FILE, &auth("acct-1", 1));
    let sign_in = provider.begin_sign_in("ann").await.unwrap();
    assert_eq!(sign_in.authorize_url(), "https://auth.openai.com/codex/device");
    assert_eq!(sign_in.domain(), "auth.openai.com");
    assert_eq!(sign_in.user_code(), Some("WXYZ-5EED"));
    assert_eq!(sign_in.prepare("ABC").unwrap_err().problem, Problem::SignInCodeFormat);
    assert_eq!(
        sign_in.submit(sign_in.prepare(" ").unwrap()).await,
        Ok(AccountStatus::Connected)
    );
    assert_eq!(sign_in.finished(), Some(true));
    assert_eq!(provider.status("ann").await, Ok(AccountStatus::Connected));
    assert_eq!(provider.status("bob").await, Ok(AccountStatus::SignedOut));
    assert_eq!(world.stored().await, compact(&auth("acct-1", 1)).unwrap());
    let created = world.engine.created();
    let login = created.iter().find(|c| c["Cmd"][0] == "login").unwrap();
    assert_eq!(login["Entrypoint"], json!([codex::BINARY]));
    assert_eq!(login["Cmd"], json!(codex::login_arguments()));
    assert!(login["Env"].to_string().contains("CODEX_HOME=/profile"));
    eventually(|| world.engine.volumes().is_empty()).await;
}

#[tokio::test]
async fn a_waiting_sign_in_holds_the_readers_step_until_cancelled() {
    let world = world().await;
    let provider = world.provider(quick());
    world.engine.queue(&world.image, login("WXYZ-5EED").held());
    let sign_in = provider.begin_sign_in("ann").await.unwrap();
    assert_eq!(sign_in.finished(), None);
    let busy = provider.begin_sign_in("ann").await.err().unwrap();
    assert_eq!(busy.problem, Problem::Unavailable);
    assert_eq!(
        provider.run(explain("ann")).await.unwrap_err().problem,
        Problem::SignedOut
    );
    sign_in.cancel();
    assert_eq!(sign_in.finished(), Some(false));
    assert_eq!(
        sign_in.submit(String::new()).await.unwrap_err().problem,
        Problem::Cancelled
    );
    eventually(|| world.engine.containers() == 0 && world.engine.volumes().is_empty()).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    world.engine.queue(&world.image, login("WXYZ-5EED").held());
    let again = provider.begin_sign_in("ann").await.unwrap();
    again.cancel();
}

#[tokio::test]
async fn a_workspace_without_device_codes_says_where_to_turn_them_on() {
    let world = world().await;
    let provider = world.provider(quick());
    let off = Transcript::new(1).stderr("Error: device code login is not enabled for this workspace\n");
    world.engine.queue(&world.image, off);
    let refused = provider.begin_sign_in("ann").await.err().unwrap();
    assert_eq!(refused, Failure::with(Problem::SignInSetting, codex::SETTING_OFF));
    world
        .engine
        .queue(&world.image, Transcript::new(2).stdout("nothing useful\n"));
    let failed = provider.begin_sign_in("ann").await.err().unwrap();
    assert_eq!(
        failed,
        Failure::with(Problem::SignInFailed, "Codex showed no device sign-in (exit 2)")
    );
    world.engine.queue(&world.image, login("WXYZ-5EED"));
    let sign_in = provider.begin_sign_in("ann").await.unwrap();
    let left_nothing = sign_in.submit(String::new()).await.unwrap_err();
    assert_eq!(
        left_nothing,
        Failure::with(Problem::SignInFailed, "Codex left no sign-in")
    );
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
        [("Codex".into(), "Codex".into()), ("gpt-first".into(), "First".into())]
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
    let mut study = explain("ann");
    study.task = "quiz".into();
    assert_eq!(provider.run(study).await.unwrap_err().problem, Problem::Unsupported);
    eventually(|| world.engine.volumes().is_empty()).await;
}

#[tokio::test]
async fn a_refreshed_sign_in_is_written_back_only_for_the_same_account() {
    let world = world().await;
    world.link(&auth("acct-1", 1)).await;
    let provider = world.provider(quick());
    let run = |world: &World| {
        world
            .engine
            .queue(&world.image, Transcript::new(0).stdout(&events(&grounded())));
    };
    run(&world);
    world.engine.file(AUTH_FILE, &auth("acct-1", 2));
    provider.run(explain("ann")).await.unwrap();
    assert_eq!(world.stored().await, compact(&auth("acct-1", 2)).unwrap());
    run(&world);
    world.engine.file(AUTH_FILE, &auth("acct-other", 3));
    provider.run(explain("ann")).await.unwrap();
    assert_eq!(world.stored().await, compact(&auth("acct-1", 2)).unwrap());
    run(&world);
    world.engine.file(AUTH_FILE, br#"{"OPENAI_API_KEY": "k"}"#);
    provider.run(explain("ann")).await.unwrap();
    assert_eq!(world.credentials(), ["refused", "refused", "completed"]);
    let reasons: Vec<Option<String>> = world.runs.last("codex").into_iter().map(|r| r.reason).collect();
    assert_eq!(
        reasons[..2],
        [
            Some("Not a ChatGPT sign-in".into()),
            Some("Another ChatGPT account".into())
        ]
    );
}

#[tokio::test]
async fn a_sign_in_since_the_run_began_wins_and_one_step_runs_at_a_time() {
    let world = world().await;
    world.link(&auth("acct-1", 1)).await;
    let provider = world.provider(Times {
        run: Duration::from_millis(800),
        ..quick()
    });
    world.engine.queue(&world.image, Transcript::new(0).held());
    world.engine.file(AUTH_FILE, &auth("acct-1", 2));
    let running = tokio::spawn({
        let provider = provider.clone();
        async move { provider.run(explain("ann")).await }
    });
    eventually(|| world.engine.containers() > 0 && world.engine.created().iter().any(|c| c["Cmd"][0] == "exec")).await;
    let busy = provider.run(explain("ann")).await.unwrap_err();
    assert_eq!(
        busy,
        Failure::with(Problem::Unavailable, "another Codex step is running for this reader")
    );
    // The reader signs in again while the run is held: the run's refresh must not overwrite it.
    world.link(&auth("acct-1", 9)).await;
    let late = running.await.unwrap().unwrap_err();
    assert_eq!(
        late,
        Failure::with(Problem::Unavailable, "Codex did not answer within 0 seconds")
    );
    assert_eq!(world.stored().await, compact(&auth("acct-1", 9)).unwrap());
    assert_eq!(world.credentials(), ["discarded"]);
    eventually(|| world.engine.containers() == 0 && world.engine.volumes().is_empty()).await;
}

#[tokio::test]
async fn a_refused_sign_in_asks_the_reader_to_sign_in_again() {
    let world = world().await;
    world.link(&auth("acct-1", 1)).await;
    let provider = world.provider(quick());
    let refused = json!({"type": "turn.failed", "error": {"message": "401 Unauthorized"}}).to_string();
    world
        .engine
        .queue(&world.image, Transcript::new(1).stdout(&format!("{refused}\n")));
    let failed = provider.run(explain("ann")).await.unwrap_err();
    assert_eq!(
        failed,
        Failure::with(Problem::SignedOut, "Codex reported the sign-in was refused")
    );
    assert_eq!(world.vault.state("ann").await.as_deref(), Some("needs_relink"));
    assert_eq!(provider.status("ann").await, Ok(AccountStatus::SignedOut));
}

#[tokio::test]
async fn disconnect_removes_the_vault_copy() {
    let world = world().await;
    world.link(&auth("acct-1", 1)).await;
    let provider = world.provider(quick());
    assert_eq!(provider.disconnect("ann").await, Ok(Disconnection::Removed));
    assert_eq!(provider.status("ann").await, Ok(AccountStatus::SignedOut));
    assert_eq!(world.vault.state("ann").await, None);
    let audit: Vec<String> = world
        .store
        .read(|db| {
            let mut statement = db.prepare("SELECT action||':'||actor FROM credential_audit ORDER BY id")?;
            let rows = statement.query_map([], |r| r.get(0))?;
            Ok::<_, wordperch_accounts::Error>(rows.collect::<rusqlite::Result<Vec<String>>>()?)
        })
        .unwrap();
    assert_eq!(audit, ["linked:reader", "removed:reader"]);
}

#[tokio::test]
async fn only_the_operator_reaches_codex_through_reader_providers() {
    let world = world().await;
    let provider: Arc<dyn AccountProvider> = Arc::new(world.provider(quick()));
    let readers = ReaderProviders::new(provider, Identity::ChatGpt).operator(Arc::new(|reader: &str| reader == "ann"));
    let refused = readers.begin("bob", Surface::Phone).await.unwrap_err();
    assert!(matches!(
        refused,
        wordperch_accounts::Error::Failure("codex_operator_only")
    ));
    assert!(matches!(
        readers.handoff("bob", Surface::Tv),
        Err(wordperch_accounts::Error::Failure("codex_operator_only"))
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
    assert!(refused.detail.unwrap().starts_with("Codex runs only in a rootless"));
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
    use wordperch_intelligence::providers::routes;
    use wordperch_intelligence::providers::task::StudyItem;
    use wordperch_intelligence::tasks::store::Tasks;

    let world = world().await;
    world.link(&auth("acct-1", 1)).await;
    world
        .store
        .write(|tx| {
            tx.execute("INSERT INTO library_series(id) VALUES('b1')", [])
                .map_err(wordperch_accounts::Error::from)
        })
        .unwrap();
    let provider = world.provider(quick());
    let readers =
        ReaderProviders::new(Arc::new(provider.clone()), Identity::ChatGpt).operator(Arc::new(|r| r == "ann"));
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
    let result = gate::run_task(&gated, &route, call, request, false).await.unwrap();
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
