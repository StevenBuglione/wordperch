use std::future::Future;
use std::sync::{Arc, LazyLock};
use std::time::Duration;
use wordperch_intelligence_api::voice::session::Backing;
use wordperch_server::Domains;

use rusqlite::Connection;
use serde_json::{Value, json};
use sha2::Digest as _;
use tokio::sync::mpsc;
use wordperch_agents::discovery::{EngineSocket, EngineStatus};
use wordperch_agents::host::ProxyFn;
use wordperch_agents::images::ImageFacts;
use wordperch_agents::runs::AgentRuns;
use wordperch_agents::runtime::{AgentRuntime, Installation};
use wordperch_agents::service::Engines;
use wordperch_harness_api::{Harnesses, Loaded, Pending};
use wordperch_intelligence::Intelligence;
use wordperch_intelligence::tasks::store::Tasks;
use wordperch_intelligence::voice::session::{Limits, Reading};
use wordperch_intelligence::voice::{self, Incoming, Outgoing, Talk, Wire};
use wordperch_intelligence_api::assistant::scope::ScopeCalls as _;
use wordperch_intelligence_api::voice::Pages;
use wordperch_intelligence_api::voice::acts::Floor;
use wordperch_intelligence_api::voice::purpose::{Purpose, Recap};
use wordperch_intelligence_api::voice::session::Ahead;
use wordperch_providers::codex::{CodexProvider, Times, Vault, compact};
use wordperch_providers::hosting::Hosting;

#[derive(Debug)]
pub(crate) struct Socket {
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
use wordperch_testkit::turns::OneTurn;
use wordperch_voice_api::VoiceAgent;

pub(crate) const BRIEF: &str = "The Lighthouse\nThey are at chapter 1, of 1 chapters.";
pub(crate) const PASSAGE: &str = "Jory keeps the key to the lighthouse, and nobody else knows where it hangs.";
pub(crate) const THREAD: &str = "thread-voice";

pub(crate) fn id(reference: &str) -> String {
    use std::fmt::Write as _;
    let digest = sha2::Sha256::digest(reference.as_bytes());
    digest.iter().fold("sha256:".to_owned(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

pub(crate) fn auth() -> Vec<u8> {
    let token = |kind: &str| format!("{kind}-{}", "5e".repeat(8));
    json!({"OPENAI_API_KEY": null, "tokens": {"id_token": token("synthetic-id"), "access_token": token("synthetic-access"),
        "refresh_token": token("synthetic-refresh"), "account_id": "acct-1"}, "last_refresh": "2026-01-01T00:00:00Z"})
    .to_string()
    .into_bytes()
}

#[derive(Debug)]
pub(crate) struct Plugins {
    shelf: Arc<dyn Harnesses>,
    pub(crate) on: std::sync::Mutex<Vec<String>>,
}

impl Harnesses for Plugins {
    fn find<'a>(&'a self, program: &'a str) -> Pending<'a, Arc<Loaded>> {
        self.shelf.find(program)
    }

    fn connected(&self) -> Option<Vec<String>> {
        Some(self.on.lock().unwrap().clone())
    }
}

pub(crate) struct World {
    dir: tempfile::TempDir,
    pub(crate) engine: FakeEngine,
    pub(crate) store: Arc<Store>,
    pub(crate) vault: Vault,
    pub(crate) provider: CodexProvider,
    pub(crate) tasks: Arc<Tasks>,
    pub(crate) image: String,
    pub(crate) floor: Floor,
    pub(crate) turns: Arc<OneTurn>,
    pub(crate) plugins: Arc<Plugins>,
}

static MIGRATED: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(DATABASE_FILE);
    migrated(&path);
    std::fs::read(&path).unwrap()
});

pub(crate) fn database(dir: &std::path::Path) -> Arc<Store> {
    let path = dir.join(DATABASE_FILE);
    std::fs::write(&path, &*MIGRATED).unwrap();
    Arc::new(Store::open(&path).unwrap())
}

fn migrated(path: &std::path::Path) {
    let db = Connection::open(path).unwrap();
    db.pragma_update(None, "synchronous", "OFF").unwrap();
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
    db.close().unwrap();
}

pub(crate) struct Machine {
    pub(crate) runtime: AgentRuntime,
    pub(crate) image: String,
    pub(crate) prepare: String,
    pub(crate) proxy: ProxyFn,
    pub(crate) unused: Duration,
}

pub(crate) async fn world() -> World {
    forgetful(Duration::from_secs(30)).await
}

pub(crate) async fn forgetful(unused: Duration) -> World {
    let dir = tempfile::tempdir().unwrap();
    let engine = FakeEngine::start(dir.path()).unwrap();
    let status = Engines::at(vec![EngineSocket::private(engine.socket())]).detect().await;
    assert!(matches!(status, EngineStatus::Ready { .. }), "{status:?}");
    let runtime = AgentRuntime::new(status, &[7u8; 32], &Installation::named("test").unwrap()).unwrap();
    engine.image("wp/codex:test", json!({"dev.wordperch.harness": "codex"}));
    engine.image("wp/prepare:test", json!({}));
    let machine = Machine {
        runtime,
        image: id("wp/codex:test"),
        prepare: id("wp/prepare:test"),
        proxy: Arc::new(|_| Box::pin(async { Ok("http://10.89.0.2:3128".to_owned()) })),
        unused,
    };
    world_on(machine, dir, engine)
}

pub(crate) fn world_on(machine: Machine, dir: tempfile::TempDir, engine: FakeEngine) -> World {
    let Machine {
        runtime,
        image,
        prepare,
        proxy,
        unused,
    } = machine;
    let store = database(dir.path());
    let aead = Arc::new(wordperch_crypto::tink::Keyset::generate().unwrap().aead().unwrap());
    let vault = Vault::new(
        Arc::clone(&store),
        Arc::new(move || Some(Arc::clone(&aead))),
        wordperch_providers::keys::Keys::of::<wordperch_accounts::Accounts>(),
        wordperch_providers::settings::Settings::of::<Intelligence>(),
    );
    let facts = ImageFacts {
        image: image.clone(),
        program: "codex".into(),
        version: wordperch_agents::recipes::bundled("codex").unwrap().version.clone(),
        revision: "r".into(),
        sha256: "00".repeat(32),
        signed: None,
    };
    let turns = Arc::new(OneTurn::default());
    let plugins = Arc::new(Plugins {
        shelf: crate::shelf::harnesses(),
        on: std::sync::Mutex::new(vec!["codex".to_owned()]),
    });
    let hosting = Hosting {
        desk: wordperch_providers::desk::Desk::at(wordperch_testkit::turns::ADDRESS, Arc::<OneTurn>::clone(&turns)),
        runtime: Some(runtime),
        verified: Arc::new(move |_| {
            let facts = facts.clone();
            Box::pin(async move { Ok(facts) })
        }),
        proxy,
        prepare: Arc::new(move || {
            let prepare = prepare.clone();
            Box::pin(async move { Ok(prepare) })
        }),
        runs: Arc::new(AgentRuns::default()),
        harnesses: Arc::<Plugins>::clone(&plugins),
    };
    let times = Times {
        prompt: Duration::from_secs(5),
        sign_in: Duration::from_secs(5),
        run: Duration::from_secs(5),
        disconnect: Duration::from_secs(2),
        unused,
    };
    let provider = CodexProvider::new(hosting, vault.clone(), None, times);
    let tasks = Tasks::new(Arc::clone(&store));
    World {
        dir,
        engine,
        store,
        vault,
        provider,
        tasks,
        image,
        floor: Floor::default(),
        turns,
        plugins,
    }
}

pub(crate) fn query<T>(store: &Store, read: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> T {
    store.read(|db| Ok::<_, wordperch_store::Error>(read(db)?)).unwrap()
}

pub(crate) fn run(store: &Store, sql: &str) {
    store
        .write(|tx| Ok::<_, wordperch_store::Error>(tx.execute_batch(sql)?))
        .unwrap();
}

pub(crate) fn line(value: &Value) -> String {
    format!("{value}\n")
}

pub(crate) fn reply(id: i64, result: &Value) -> String {
    line(&json!({"id": id, "result": result}))
}

pub(crate) fn note(method: &str, params: &Value) -> String {
    line(&json!({"method": format!("thread/realtime/{method}"), "params": params}))
}

pub(crate) fn opened(account: &str) -> Transcript {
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

pub(crate) fn conversation() -> Transcript {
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

pub(crate) fn base64(bytes: &[u8]) -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

pub(crate) struct Device {
    pub(crate) to: mpsc::Sender<Incoming>,
    pub(crate) from: mpsc::Receiver<Outgoing>,
    pub(crate) session: tokio::task::JoinHandle<()>,
}

pub(crate) fn unmoved() -> Reading {
    Reading {
        href: "c1.xhtml".into(),
        offset: 0,
        until: None,
        tracked: false,
        lost: Arc::new(|| None),
    }
}

impl World {
    pub(crate) fn folder(&self) -> &std::path::Path {
        self.dir.path()
    }

    pub(crate) async fn link(&self) {
        self.vault
            .link("ann", zeroize::Zeroizing::new(compact(&auth()).unwrap()))
            .await
            .unwrap();
    }

    pub(crate) async fn talk(&self, reader: &str, limits: Limits) -> Device {
        self.talk_with(Arc::new(self.provider.voice().await.in_band()), reader, limits, false)
    }

    pub(crate) fn talk_with(&self, agent: Arc<dyn VoiceAgent>, reader: &str, limits: Limits, numbered: bool) -> Device {
        self.talk_reading(agent, reader, limits, numbered, unmoved())
    }

    pub(crate) fn talk_reading(
        &self,
        agent: Arc<dyn VoiceAgent>,
        reader: &str,
        limits: Limits,
        numbered: bool,
        reading: Reading,
    ) -> Device {
        self.conversation(agent, reader, limits, (numbered, false), reading)
    }

    pub(crate) fn live_with(&self, agent: Arc<dyn VoiceAgent>, limits: Limits) -> Device {
        self.conversation(agent, "ann", limits, (true, true), unmoved())
    }

    pub(crate) fn goes_on(
        &self,
        agent: Arc<dyn VoiceAgent>,
        earlier: Vec<wordperch_harness_api::EarlierMessage>,
        backing: Option<Arc<dyn Backing>>,
    ) -> Device {
        Self::begins(Talk {
            earlier,
            backing,
            ..self.asked(agent, "ann", Limits::default(), (true, true), unmoved())
        })
    }

    pub(crate) fn purposeful(
        &self,
        agent: Arc<dyn VoiceAgent>,
        purpose: Purpose,
        (limits, reading): (Limits, Reading),
    ) -> Device {
        let words = PASSAGE.to_owned();
        Self::begins(Talk {
            purpose: Some(Recap { purpose, words }),
            ..self.asked(agent, "ann", limits, (true, true), reading)
        })
    }

    pub(crate) fn live_reading(&self, agent: Arc<dyn VoiceAgent>, reading: Reading) -> Device {
        self.live_within(agent, Limits::default(), reading)
    }

    pub(crate) fn live_within(&self, agent: Arc<dyn VoiceAgent>, limits: Limits, reading: Reading) -> Device {
        self.conversation(agent, "ann", limits, (true, true), reading)
    }

    fn conversation(
        &self,
        agent: Arc<dyn VoiceAgent>,
        reader: &str,
        limits: Limits,
        (numbered, live): (bool, bool),
        reading: Reading,
    ) -> Device {
        Self::begins(self.asked(agent, reader, limits, (numbered, live), reading))
    }

    pub(crate) fn shown(&self, agent: Arc<dyn VoiceAgent>, reading: Reading) -> Device {
        Self::begins(self.showing(agent, reading))
    }

    pub(crate) fn helped(&self, agent: Arc<dyn VoiceAgent>, backing: Arc<dyn Backing>, reading: Reading) -> Device {
        Self::begins(Talk {
            backing: Some(backing),
            ..self.showing(agent, reading)
        })
    }

    fn showing(&self, agent: Arc<dyn VoiceAgent>, reading: Reading) -> Talk {
        let read = |db: &Connection| {
            let read = Intelligence::read_scope::<Domains>(db, "ann", "e1", "b1")?;
            Ok::<_, wordperch_store::Error>((read, voice::ahead::<Domains>(db, "ann", "e1")?))
        };
        let (read, ahead) = self.store.read(read).unwrap();
        Talk {
            read: Some(read),
            brief: Some(BRIEF.into()),
            ahead,
            shows: true,
            thinks: true,
            ..self.asked(agent, "ann", Limits::default(), (true, true), reading)
        }
    }

    fn asked(
        &self,
        agent: Arc<dyn VoiceAgent>,
        reader: &str,
        limits: Limits,
        (numbered, live): (bool, bool),
        reading: Reading,
    ) -> Talk {
        Talk {
            id: wordperch_store::uuid().unwrap(),
            known: None,
            backing: None,
            tasks: Arc::clone(&self.tasks),
            agent,
            reader: reader.into(),
            book: Some("b1".into()),
            title: "The Lighthouse".into(),
            passage: PASSAGE.into(),
            read: None,
            brief: None,
            ahead: Ahead::default(),
            saves: None,
            thread: None,
            earlier: Vec::new(),
            model: None,
            shows: false,
            thinks: false,
            cards: false,
            pages: Pages::default(),
            purpose: None,
            spoken: true,
            language: "en".into(),
            voice: None,
            actions: wordperch_harness_api::ACTIONS.map(str::to_owned).to_vec(),
            floor: self.floor.clone(),
            numbered,
            reading,
            live,
            limits,
        }
    }

    fn begins(talk: Talk) -> Device {
        let (to, incoming) = mpsc::channel(16);
        let (outgoing, from) = mpsc::channel(16);
        let session = tokio::spawn(async move {
            let mut socket = Socket { incoming, outgoing };
            voice::talk::<Domains>(talk, &mut socket).await;
        });
        Device { to, from, session }
    }

    pub(crate) fn operation(&self) -> (String, String, String, String) {
        query(&self.store, |db| {
            db.query_row(
                "SELECT task, model, state, charge FROM ai_operation WHERE principal_id='ann'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
        })
    }

    pub(crate) fn task(&self) -> (String, String, Option<String>) {
        query(&self.store, |db| {
            db.query_row(
                "SELECT kind, status, problem FROM ai_task WHERE principal_id='ann'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
        })
    }

    pub(crate) fn sent(&self) -> Vec<Value> {
        self.engine
            .inputs()
            .iter()
            .filter_map(|input| serde_json::from_slice(&input.bytes).ok())
            .collect()
    }
}

impl Device {
    pub(crate) async fn next(&mut self) -> Outgoing {
        tokio::time::timeout(Duration::from_secs(10), self.from.recv())
            .await
            .unwrap()
            .unwrap()
    }

    pub(crate) async fn json(&mut self) -> Value {
        let text = match self.next().await {
            Outgoing::Text(text) => Ok(text),
            other @ (Outgoing::Binary(_) | Outgoing::Close(..)) => Err(other),
        };
        serde_json::from_str(&text.unwrap()).unwrap()
    }

    pub(crate) async fn say(&self, value: Value) {
        self.to.send(Incoming::Text(value.to_string())).await.unwrap();
    }

    pub(crate) async fn ended(&mut self, reason: &str) {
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
