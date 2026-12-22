#![expect(clippy::unwrap_used, reason = "tests stop at the first failure")]

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;
use wordperch_server::Domains;

use rusqlite::Connection;
use serde_json::{Value, json};
use sha2::Digest as _;
use tokio::sync::mpsc;
use wordperch_agents::discovery::{EngineSocket, EngineStatus};
use wordperch_agents::images::ImageFacts;
use wordperch_agents::runs::AgentRuns;
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::service::Engines;
use wordperch_intelligence::providers::codex::{self, CodexProvider, Times, Vault, compact};
use wordperch_intelligence::providers::hosting::Hosting;
use wordperch_intelligence::tasks::store::Tasks;
use wordperch_intelligence::voice::session::Limits;
use wordperch_intelligence::voice::{self, Incoming, Outgoing, Talk, Wire};

#[derive(Debug)]
struct Socket {
    incoming: mpsc::Receiver<Incoming>,
    outgoing: mpsc::Sender<Outgoing>,
}

impl Wire for Socket {
    fn recv(&mut self) -> impl Future<Output = Option<Incoming>> + Send {
        self.incoming.recv()
    }

    async fn send(&self, frame: Outgoing) {
        drop(self.outgoing.send(frame).await);
    }
}
use wordperch_store::{DATABASE_FILE, Store, migrations};
use wordperch_testkit::engine::{FakeEngine, Transcript};

const PASSAGE: &str = "Jory keeps the key to the lighthouse, and nobody else knows where it hangs.";
const THREAD: &str = "thread-voice";

fn id(reference: &str) -> String {
    use std::fmt::Write as _;
    let digest = sha2::Sha256::digest(reference.as_bytes());
    digest.iter().fold("sha256:".to_owned(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

fn auth() -> Vec<u8> {
    let token = |kind: &str| format!("{kind}-{}", "5e".repeat(8));
    json!({"OPENAI_API_KEY": null, "tokens": {"id_token": token("synthetic-id"), "access_token": token("synthetic-access"),
        "refresh_token": token("synthetic-refresh"), "account_id": "acct-1"}, "last_refresh": "2026-01-01T00:00:00Z"})
    .to_string()
    .into_bytes()
}

struct World {
    _dir: tempfile::TempDir,
    engine: FakeEngine,
    store: Arc<Store>,
    vault: Vault,
    provider: CodexProvider,
    tasks: Arc<Tasks>,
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
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('bob','c1',2,'Bob',x'01',1);
         INSERT INTO library_series(id) VALUES('b1');
         INSERT INTO server_setting(name, value) VALUES('ai.codex_operator', 'ann'), ('ai.codex_voice', 'true');",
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
    let runtime = AgentRuntime::new(status, &[7u8; 32]).unwrap();
    engine.image("wp/codex:test", json!({"dev.wordperch.harness": "codex"}));
    engine.image("wp/prepare:test", json!({}));
    let (image, prepare) = (id("wp/codex:test"), id("wp/prepare:test"));
    let store = database(dir.path());
    let aead = Arc::new(wordperch_crypto::tink::Keyset::generate().unwrap().aead().unwrap());
    let vault = Vault::new(
        Arc::clone(&store),
        Arc::new(move || Some(Arc::clone(&aead))),
        wordperch_intelligence::providers::keys::Keys::of::<wordperch_accounts::Accounts>(),
    );
    let facts = ImageFacts {
        image: image.clone(),
        program: "codex".into(),
        version: wordperch_agents::recipes::bundled("codex").unwrap().version.clone(),
        revision: "r".into(),
        sha256: "00".repeat(32),
        signed: None,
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
        runs: Arc::new(AgentRuns::default()),
        harnesses: wordperch_plugins::harness::Shipped::shared(),
    };
    let times = Times {
        prompt: Duration::from_secs(5),
        sign_in: Duration::from_secs(5),
        run: Duration::from_secs(5),
        disconnect: Duration::from_secs(2),
    };
    let provider = CodexProvider::new(hosting, vault.clone(), None, times);
    let tasks = Tasks::new(Arc::clone(&store));
    World {
        _dir: dir,
        engine,
        store,
        vault,
        provider,
        tasks,
        image,
    }
}

fn query<T>(store: &Store, read: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> T {
    store.read(|db| Ok::<_, wordperch_store::Error>(read(db)?)).unwrap()
}

fn run(store: &Store, sql: &str) {
    store
        .write(|tx| Ok::<_, wordperch_store::Error>(tx.execute_batch(sql)?))
        .unwrap();
}

fn line(value: &Value) -> String {
    format!("{value}\n")
}

fn reply(id: i64, result: &Value) -> String {
    line(&json!({"id": id, "result": result}))
}

fn note(method: &str, params: &Value) -> String {
    line(&json!({"method": format!("thread/realtime/{method}"), "params": params}))
}

fn opened(account: &str) -> Transcript {
    Transcript::new(0)
        .input()
        .stdout(&reply(1, &json!({})))
        .input()
        .input()
        .stdout(&reply(2, &json!({"account": {"type": account}})))
        .input()
        .stdout(&reply(3, &json!({"thread": {"id": THREAD}})))
        .input()
        .stdout(&reply(4, &json!({})))
        .stdout(&note("started", &json!({"threadId": THREAD})))
}

fn conversation() -> Transcript {
    opened("chatgpt")
        .input()
        .stdout(&reply(5, &json!({})))
        .stdout(&note(
            "transcript/done",
            &json!({"threadId": THREAD, "role": "user", "text": "Who keeps the key?"}),
        ))
        .stdout(&note(
            "transcript/done",
            &json!({"threadId": THREAD, "role": "assistant", "text": "Jory keeps the key."}),
        ))
        .stdout(&note(
            "outputAudio/delta",
            &json!({"threadId": THREAD, "audio": {"data": base64(&[3u8; 960]), "sampleRate": 24000, "numChannels": 1}}),
        ))
        .input()
        .stdout(&reply(6, &json!({})))
        .stdout(&note("closed", &json!({"threadId": THREAD, "reason": null})))
}

fn base64(bytes: &[u8]) -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

struct Device {
    to: mpsc::Sender<Incoming>,
    from: mpsc::Receiver<Outgoing>,
    session: tokio::task::JoinHandle<()>,
}

impl World {
    async fn link(&self) {
        self.vault
            .link("ann", zeroize::Zeroizing::new(compact(&auth()).unwrap()))
            .await
            .unwrap();
    }

    fn talk(&self, reader: &str, limits: Limits) -> Device {
        let (to, incoming) = mpsc::channel(16);
        let (outgoing, from) = mpsc::channel(16);
        let talk = Talk {
            tasks: Arc::clone(&self.tasks),
            provider: self.provider.clone(),
            reader: reader.into(),
            book: "b1".into(),
            title: "The Lighthouse".into(),
            passage: PASSAGE.into(),
            spoken: true,
            limits,
        };
        let session = tokio::spawn(async move {
            let mut socket = Socket { incoming, outgoing };
            voice::talk::<Domains>(talk, &mut socket).await;
        });
        Device { to, from, session }
    }

    fn operation(&self) -> (String, String, String, String) {
        query(&self.store, |db| {
            db.query_row(
                "SELECT task, model, state, charge FROM ai_operation WHERE principal_id='ann'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
        })
    }

    fn task(&self) -> (String, String, Option<String>) {
        query(&self.store, |db| {
            db.query_row(
                "SELECT kind, status, problem FROM ai_task WHERE principal_id='ann'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
        })
    }

    fn sent(&self) -> Vec<Value> {
        self.engine
            .inputs()
            .iter()
            .filter_map(|input| serde_json::from_slice(&input.bytes).ok())
            .collect()
    }
}

impl Device {
    async fn next(&mut self) -> Outgoing {
        tokio::time::timeout(Duration::from_secs(10), self.from.recv())
            .await
            .unwrap()
            .unwrap()
    }

    async fn json(&mut self) -> Value {
        let text = match self.next().await {
            Outgoing::Text(text) => Ok(text),
            other @ (Outgoing::Binary(_) | Outgoing::Close(..)) => Err(other),
        };
        serde_json::from_str(&text.unwrap()).unwrap()
    }

    async fn say(&self, value: Value) {
        self.to.send(Incoming::Text(value.to_string())).await.unwrap();
    }

    async fn ended(&mut self, reason: &str) {
        let ended = self.json().await;
        assert_eq!(
            (
                ended.get("type").and_then(Value::as_str),
                ended.get("reason").and_then(Value::as_str)
            ),
            (Some("ended"), Some(reason)),
            "{ended}"
        );
        assert!(ended.get("seconds").is_some_and(Value::is_u64));
        assert_eq!(self.next().await, Outgoing::Close(1000, "ended".into()));
    }
}

#[tokio::test]
async fn a_spoken_question_is_heard_answered_and_ends_with_a_receipt() {
    let world = world().await;
    world.link().await;
    world.engine.queue(&world.image, conversation());
    let mut device = world.talk("ann", Limits::default());
    assert_eq!(device.json().await, json!({"type": "connected"}));
    device.say(json!({"type": "listen"})).await;
    device.to.send(Incoming::Binary(vec![0; 1_920])).await.unwrap();
    assert_eq!(
        device.json().await,
        json!({"type": "heard", "text": "Who keeps the key?", "final": true})
    );
    assert_eq!(
        device.json().await,
        json!({"type": "answer", "text": "Jory keeps the key.", "final": true})
    );
    assert_eq!(device.next().await, Outgoing::Binary(vec![3; 960]));
    device.say(json!({"type": "end"})).await;
    device.ended("ended").await;
    device.session.await.unwrap();

    let sent = world.sent();
    let methods: Vec<&str> = sent.iter().filter_map(|p| p["method"].as_str()).collect();
    assert_eq!(
        methods,
        [
            "initialize",
            "initialized",
            "account/read",
            "thread/start",
            "thread/realtime/start",
            "thread/realtime/appendAudio",
            "thread/realtime/stop"
        ]
    );
    let start = &sent[4]["params"];
    assert_eq!(start["threadId"], THREAD);
    assert_eq!(start["outputModality"], "audio");
    assert_eq!(start["clientManagedHandoffs"], true);
    assert_eq!(start["prompt"], codex::PROMPT);
    let context = format!("The reader is reading The Lighthouse. The passage on their screen:\n\n{PASSAGE}");
    assert_eq!(start["initialItems"], json!([{"role": "developer", "text": context}]));
    let audio = &sent[5]["params"]["audio"];
    assert_eq!(
        (
            audio["sampleRate"].as_i64(),
            audio["numChannels"].as_i64(),
            audio["samplesPerChannel"].as_i64()
        ),
        (Some(24_000), Some(1), Some(960))
    );
    assert_eq!(audio["data"], base64(&[0; 1_920]));
    let manifest: Value = serde_json::from_str(include_str!("../../../plugins/harnesses/codex/plugin.json")).unwrap();
    let app_server = &manifest["harness"]["conversation"]["arguments"];
    assert!(world.engine.created().iter().any(|c| c["Cmd"] == *app_server));

    let receipt = world.operation();
    assert_eq!(
        receipt,
        (
            "voice".into(),
            "ChatGPT voice".into(),
            "completed".into(),
            "allowance".into()
        )
    );
    assert_eq!(world.task(), ("talk".into(), "done".into(), None));
    assert!(world.engine.volumes().is_empty(), "the step's volume is removed");
    assert_eq!(world.vault.state("ann").await.as_deref(), Some("linked"));
}

#[tokio::test]
async fn speech_outside_a_window_and_muted_answers_are_dropped() {
    let world = world().await;
    world.link().await;
    let transcript = opened("chatgpt")
        .input()
        .stdout(&reply(5, &json!({})))
        .stdout(&note(
            "transcript/delta",
            &json!({"threadId": THREAD, "role": "assistant", "delta": "Jory"}),
        ))
        .stdout(&note(
            "transcript/delta",
            &json!({"threadId": "other", "role": "user", "delta": "ignored"}),
        ))
        .stdout(&note(
            "transcript/delta",
            &json!({"threadId": THREAD, "role": "user", "delta": "Who"}),
        ))
        .input()
        .stdout(&reply(6, &json!({})));
    world.engine.queue(&world.image, transcript);
    let mut device = world.talk("ann", Limits::default());
    assert_eq!(device.json().await, json!({"type": "connected"}));
    device.to.send(Incoming::Binary(vec![0; 1_920])).await.unwrap();
    device.say(json!({"type": "cancel"})).await;
    device
        .say(json!({"type": "text", "text": "  Who keeps the key?  "}))
        .await;
    assert_eq!(
        device.json().await,
        json!({"type": "answer", "text": "Jory", "final": false})
    );
    assert_eq!(
        device.json().await,
        json!({"type": "heard", "text": "Who", "final": false})
    );
    device.say(json!({"type": "end"})).await;
    device.ended("ended").await;
    let text = world
        .sent()
        .into_iter()
        .find(|p| p["method"] == "thread/realtime/appendText")
        .unwrap();
    assert_eq!(
        text["params"],
        json!({"threadId": THREAD, "text": "Who keeps the key?", "role": "user"})
    );
    assert!(
        !world
            .sent()
            .iter()
            .any(|p| p["method"] == "thread/realtime/appendAudio")
    );
}

#[tokio::test]
async fn a_revoked_sign_in_drops_the_session_and_asks_to_sign_in_again() {
    let world = world().await;
    world.link().await;
    let transcript = opened("chatgpt").stdout(&note(
        "error",
        &json!({"threadId": THREAD, "message": "unexpected status 401 Unauthorized: Your refresh token was revoked."}),
    ));
    world.engine.queue(&world.image, transcript);
    let mut device = world.talk("ann", Limits::default());
    assert_eq!(device.json().await, json!({"type": "connected"}));
    assert_eq!(
        device.json().await,
        json!({"type": "dropped", "code": "signed_out", "reason": voice::SIGNED_OUT})
    );
    device.ended("dropped").await;
    assert_eq!(
        world.task(),
        ("talk".into(), "failed".into(), Some("codex_voice_dropped".into()))
    );
    assert_eq!(world.operation().2, "completed");
    for _ in 0..200 {
        if world.vault.state("ann").await.as_deref() == Some("needs_relink") {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the sign-in was never marked");
}

#[tokio::test]
async fn stop_in_activity_ends_the_session() {
    let world = world().await;
    world.link().await;
    world
        .engine
        .queue(&world.image, opened("chatgpt").input().stdout(&reply(5, &json!({}))));
    let mut device = world.talk("ann", Limits::default());
    assert_eq!(device.json().await, json!({"type": "connected"}));
    let running = world.tasks.list("ann").unwrap().running;
    assert_eq!(running.len(), 1);
    let task = &running[0];
    assert_eq!(task.provider.as_ref().map(|p| p.label.as_str()), Some("ChatGPT voice"));
    world.tasks.cancel("ann", &task.id).unwrap();
    device.ended("stopped").await;
    assert_eq!(world.task(), ("talk".into(), "stopped".into(), None));
}

#[tokio::test]
async fn a_window_closes_unheard_and_a_quiet_session_ends() {
    let world = world().await;
    world.link().await;
    world
        .engine
        .queue(&world.image, opened("chatgpt").input().stdout(&reply(5, &json!({}))));
    let limits = Limits {
        max: 60,
        idle: 3,
        listen: 1,
    };
    let mut device = world.talk("ann", limits);
    assert_eq!(device.json().await, json!({"type": "connected"}));
    device.say(json!({"type": "listen"})).await;
    assert_eq!(device.json().await, json!({"type": "heard", "text": "", "final": true}));
    device.ended("idle").await;
}

#[tokio::test]
async fn a_signed_out_or_other_account_is_refused_before_anything_is_sent() {
    let world = world().await;
    let mut device = world.talk("ann", Limits::default());
    assert_eq!(
        device.json().await,
        json!({"type": "denied", "code": "signed_out", "reason": voice::SIGNED_OUT})
    );
    assert_eq!(device.next().await, Outgoing::Close(1008, "signed_out".into()));
    assert_eq!(world.operation().2, "refused");
    assert_eq!(world.engine.containers(), 0);

    world.link().await;
    world.engine.queue(&world.image, opened("apiKey"));
    run(&world.store, "DELETE FROM ai_operation");
    let mut device = world.talk("ann", Limits::default());
    assert_eq!(device.json().await["code"], "signed_out");
    assert_eq!(world.operation().2, "refused");
}

#[tokio::test]
async fn only_the_operator_with_the_voice_on_may_talk() {
    let world = world().await;
    let refusal = |reader: &str| world.store.read(|db| voice::refusal(db, reader)).unwrap();
    assert_eq!(refusal("ann"), None);
    assert_eq!(refusal("bob").map(|r| r.0), Some("codex_operator_only"));
    run(
        &world.store,
        "UPDATE server_setting SET value='false' WHERE name='ai.codex_voice'",
    );
    assert_eq!(refusal("ann"), Some(("codex_voice_off", voice::OFF)));
}

#[tokio::test]
async fn the_passage_is_taken_from_what_the_reader_has_read() {
    let world = world().await;
    run(
        &world.store,
        "INSERT INTO reading_edition(id, series_id, source_sha256, text_version) VALUES('e1', 'b1', 'x', 'wp-epub-text-1');
                 INSERT INTO reading_resource(edition_id, href, text, sha256)
                   VALUES('e1', 'c1.xhtml', 'Alpha one.\n\nBeta two.\n\nGamma three.\n\nDelta four.', 'h');
                 INSERT INTO reading_block(edition_id, id, href, spine_index, start_utf16, end_utf16, sha256) VALUES
                   ('e1', 'p1', 'c1.xhtml', 0, 0, 10, 'h'), ('e1', 'p2', 'c1.xhtml', 0, 12, 21, 'h'),
                   ('e1', 'p3', 'c1.xhtml', 0, 23, 35, 'h'), ('e1', 'p4', 'c1.xhtml', 0, 37, 48, 'h');
                 INSERT INTO confirmed_reading_range VALUES('ann', 'e1', 'c1.xhtml', 0, 35);",
    );
    let passage = |book: &str, offset: i32| {
        world
            .store
            .read(|db| voice::passage::<Domains>(db, "ann", book, "c1.xhtml", offset))
            .map_err(|e| e.to_string())
    };
    assert_eq!(passage("b1", 30).unwrap(), "Alpha one.\n\nBeta two.\n\nGamma three.");
    assert_eq!(passage("b1", 14).unwrap(), "Alpha one.\n\nBeta two.");
    assert_eq!(passage("b1", 40).unwrap_err(), "passage_out_of_reach");
    assert_eq!(passage("b2", 0).unwrap_err(), "book_not_prepared");
    run(
        &world.store,
        "INSERT INTO ai_book_policy(principal_id, book_id, revision, private) VALUES('ann','b1',1,1)",
    );
    assert_eq!(passage("b1", 30).unwrap_err(), "book_private");
}
