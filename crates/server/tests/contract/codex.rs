use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rusqlite::Connection;
use serde_json::{Value, json};
use wordperch_providers::codex::{CodexProvider, Times, Vault};
use wordperch_store::{DATABASE_FILE, Store, migrations};
use wordperch_testkit::engine::{Program, Reaction, Transcript};
use wordperch_testkit::provider::adapter::Adapter;
use wordperch_testkit::provider::{
    AccountModel, Branding, Declaration, Destination, Execution, LaunchMode, ModelDiscovery, ModelInfo, ModelSource,
    Provider, SignInMethod, Steer, Subject,
};

use super::common::{self, Bench, EVIDENCE, MEANING, PASSAGE, UNGROUNDED, command, fill, lock};

const PREPARE: &str = "wp/prepare:test";

fn declaration() -> Declaration {
    let mut recipe = common::recipe(
        "codex",
        &wordperch_agents::recipes::bundled("codex").unwrap().version,
        "https://github.com/openai/codex/releases/download/rust-v0.180.0/codex-x86_64-unknown-linux-musl.tar.gz",
        "5e71d014a798f154f0bf569f7b3b580b6506ddc3981fadbe8c7947c9bb8ea008",
        LaunchMode::StreamJson,
    );
    recipe.egress = common::hosts(&["openai.com", "*.openai.com", "chatgpt.com", "*.chatgpt.com"]);
    recipe.sign_in = SignInMethod::DeviceCode;
    Declaration {
        id: "codex".into(),
        label: "ChatGPT".into(),
        execution: Execution::Harness,
        destination: Destination::Remote,
        recipient: "openai".into(),
        payer: "chatgpt-plan".into(),
        account: AccountModel::ReaderSignIn,
        tasks: common::written_tasks(),
        disclosure: common::disclosure(
            "Uses your own ChatGPT plan's allowance. WordPerch and your household pay nothing.",
            "Your question and the passages it needs go to OpenAI, under your ChatGPT account's data settings.",
            "OpenAI's Terms of Use apply to your ChatGPT account. Codex runs unmodified.",
            "Open OpenAI's page on your phone or computer and type the code shown. Your sign-in is kept only in your vault on this server.",
        ),
        recipe: Some(recipe),
        device_sign_in: None,
        hosts: Vec::new(),
        branding: Some(Branding {
            monogram: "CG".into(),
            site: Some("chatgpt.com".into()),
            via: None,
        }),
        models: Some(ModelDiscovery {
            source: ModelSource::Configured,
            models: Vec::new(),
        }),
        actions: Vec::new(),
    }
}

fn token(kind: &str) -> String {
    format!("synthetic-{kind}-{}", "5e".repeat(8))
}

fn auth() -> Vec<u8> {
    json!({"OPENAI_API_KEY": null, "tokens": {"id_token": token("id"), "access_token": token("access"),
        "refresh_token": token("refresh"), "account_id": "acct-5eed"}, "last_refresh": "2026-01-01T00:00:00Z"})
    .to_string()
    .into_bytes()
}

#[derive(Default)]
struct StandIn {
    ran: AtomicUsize,
    stall: AtomicBool,
    unground: AtomicBool,
    deny: AtomicBool,
    revoked: AtomicBool,
    schema: Mutex<Option<Value>>,
}

fn line(value: &Value) -> String {
    format!("{value}\n")
}

impl StandIn {
    fn login(&self) -> Transcript {
        let exit = i64::from(self.deny.swap(false, Ordering::SeqCst));
        Transcript::new(exit)
            .stderr("Follow these steps to sign in with ChatGPT using device code authorization:\n")
            .stderr("1. Open this link in your browser and sign in to your account\n   https://auth.openai.com/codex/device\n")
            .stderr("2. Enter this one-time code (expires in 15 minutes)\n   WXYZ-5EED\n")
            .ends_after(Duration::from_millis(400))
    }

    fn exec(&self, arguments: &[String]) -> Transcript {
        let start = json!({"type": "thread.started", "thread_id": "th_5eedc000-1"});
        if self.revoked.load(Ordering::SeqCst) {
            let failed = json!({"type": "turn.failed", "error": {"message": "401 Unauthorized"}});
            return Transcript::new(1).input().stdout(&(line(&start) + &line(&failed)));
        }
        if self.stall.swap(false, Ordering::SeqCst) {
            return Transcript::new(0).input().held();
        }
        self.ran.fetch_add(1, Ordering::SeqCst);
        let evidence = if self.unground.swap(false, Ordering::SeqCst) {
            UNGROUNDED
        } else {
            EVIDENCE
        };
        let schema = lock(&self.schema).clone().unwrap_or_default();
        let message = if arguments.iter().any(|a| a == "--output-schema") {
            fill("", &schema, evidence, "Elinor").to_string()
        } else {
            format!("{MEANING} [1]")
        };
        let events = [
            start,
            json!({"type": "turn.started"}),
            json!({"type": "item.completed", "item": {"id": "i1", "type": "agent_message", "text": message}}),
            json!({"type": "turn.completed", "usage": {"input_tokens": 120, "cached_input_tokens": 0, "output_tokens": 30}}),
        ];
        Transcript::new(0)
            .input()
            .stdout(&events.iter().map(line).collect::<String>())
    }
}

impl Program for StandIn {
    fn start(&self, spec: &Value) -> Option<Transcript> {
        match command(spec).first().map(String::as_str) {
            Some("login") => Some(self.login()),
            Some("exec") => Some(self.exec(&command(spec))),
            _ if filling(spec) => Some(Transcript::new(0).input()),
            _ => None,
        }
    }

    fn read(&self, spec: &Value, archive: &[u8]) -> Reaction {
        if filling(spec) {
            let schema = common::uploaded(archive, "answer.schema.json");
            *lock(&self.schema) = schema.and_then(|schema| serde_json::from_str(&schema).ok());
        }
        Reaction::default()
    }
}

fn filling(spec: &Value) -> bool {
    spec["Image"].as_str() == Some(common::id(PREPARE).as_str())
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
    db.execute_batch("INSERT INTO library_connection(id, generation, base_url) VALUES('c1', 1, 'http://kavita.test');")
        .unwrap();
    for (index, reader) in [(1, "reader-a"), (2, "reader-b"), (3, "reader-c")] {
        db.execute(
            "INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES(?1,'c1',?2,'Reader',x'01',1)",
            rusqlite::params![reader, index],
        )
        .unwrap();
    }
    drop(db);
    Arc::new(Store::open(&path).unwrap())
}

pub(crate) fn vault(dir: &std::path::Path) -> Vault {
    let aead = Arc::new(wordperch_crypto::tink::Keyset::generate().unwrap().aead().unwrap());
    Vault::new(
        database(dir),
        Arc::new(move || Some(Arc::clone(&aead))),
        wordperch_providers::keys::Keys::of::<wordperch_accounts::Accounts>(),
        wordperch_providers::settings::Settings::of::<wordperch_intelligence::Intelligence>(),
    )
}

struct CodexSubject {
    _engine: Bench,
    _dir: tempfile::TempDir,
    stand_in: Arc<StandIn>,
    provider: Adapter<CodexProvider>,
}

pub(crate) async fn open() -> Arc<dyn Subject> {
    let engine = common::engine().await;
    engine
        .engine
        .image("wp/codex:test", json!({"dev.wordperch.harness": "codex"}));
    let image = common::id("wp/codex:test");
    let stand_in = Arc::new(StandIn::default());
    for image in [image.clone(), common::id(PREPARE)] {
        engine.engine.program(&image, Arc::<StandIn>::clone(&stand_in));
    }
    engine.engine.file("/profile/auth.json", &auth());
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let times = Times {
        prompt: Duration::from_secs(5),
        sign_in: Duration::from_secs(5),
        run: Duration::from_secs(10),
        disconnect: Duration::from_secs(5),
        unused: Duration::from_secs(30),
    };
    let hosting = engine.hosting(
        &image,
        "codex",
        &wordperch_agents::recipes::bundled("codex").unwrap().version,
        &"00".repeat(32),
    );
    let codex = CodexProvider::new(hosting, vault, None, times);
    let route = codex.route_model().to_owned();
    let models = Arc::new(move |_| {
        let model = ModelInfo::new(&route, &wordperch_core::utf16::take(&route, 60));
        common::boxed(async move { Ok(vec![model]) })
    });
    Arc::new(CodexSubject {
        _engine: engine,
        _dir: dir,
        stand_in,
        provider: Adapter::new(codex, declaration(), models),
    })
}

impl Subject for CodexSubject {
    fn provider(&self) -> &dyn Provider {
        &self.provider
    }

    fn passage(&self) -> &str {
        PASSAGE
    }

    fn good_code(&self) -> Option<String> {
        None
    }

    fn refused_code(&self) -> Option<String> {
        None
    }

    fn stall_next_run(&self) {
        self.stand_in.stall.store(true, Ordering::SeqCst);
    }

    fn stalled(&self) -> bool {
        !self.stand_in.stall.load(Ordering::SeqCst)
    }

    fn refuse_next_sign_in(&self) {
        self.stand_in.deny.store(true, Ordering::SeqCst);
    }

    fn sent(&self) -> Option<usize> {
        Some(self.stand_in.ran.load(Ordering::SeqCst))
    }

    fn unground_next_answer(&self) -> bool {
        self.stand_in.unground.store(true, Ordering::SeqCst);
        true
    }

    fn revoke(&self, _reader: &str) -> bool {
        self.stand_in.revoked.store(true, Ordering::SeqCst);
        true
    }

    fn secrets(&self) -> Vec<String> {
        vec![token("id"), token("access"), token("refresh")]
    }

    fn waived(&self) -> Vec<(Steer, &'static str)> {
        vec![
            (
                Steer::Limited,
                "Codex picks its model inside the program, which reports no output limit before a turn starts",
            ),
            (
                Steer::Interrupted,
                "the stand-in program can't cut a turn short in the middle; a stalled one is cancelled instead",
            ),
        ]
    }
}
