//! The ChatGPT plan through Codex (Kotlin `CodexProviderContractTest`) on the fake engine and the real schema. A
//! stand-in Codex answers each container: `login` shows a device code and, a moment later, leaves a synthetic
//! sign-in (or is refused), and `exec` answers in Codex's event stream, or reports the sign-in revoked.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use rusqlite::Connection;
use serde_json::{Value, json};
use wordperch_intelligence::providers::codex::{self, CodexProvider, Times, Vault};
use wordperch_store::{DATABASE_FILE, Store, migrations};
use wordperch_testkit::engine::{Program, Transcript};
use wordperch_testkit::provider::adapter::Adapter;
use wordperch_testkit::provider::{
    AccountModel, Branding, Declaration, Destination, Execution, LaunchMode, ModelDiscovery, ModelInfo, ModelSource,
    Provider, SignInMethod, Steer, Subject, TaskCapability,
};

use super::common::{self, Bench, EVIDENCE, MEANING, PASSAGE, UNGROUNDED, command};

/// `CodexProvider.DECLARATION`, restated.
fn declaration() -> Declaration {
    let mut recipe = common::recipe(
        "codex",
        codex::VERSION,
        "https://github.com/openai/codex/releases/download/rust-v0.177.4/codex-x86_64-unknown-linux-musl.tar.gz",
        "ce7f935d57c42f85e579062da33705e99bd1f88dd174d2abd866db077e63d22c",
        LaunchMode::StreamJson,
    );
    recipe.egress = common::hosts(&["openai.com", "*.openai.com", "chatgpt.com", "*.chatgpt.com"]);
    recipe.sign_in = SignInMethod::DeviceCode;
    Declaration {
        id: "codex".into(),
        label: "ChatGPT plan with Codex".into(),
        execution: Execution::Harness,
        destination: Destination::Remote,
        recipient: "openai".into(),
        payer: "chatgpt-plan".into(),
        account: AccountModel::ReaderSignIn,
        tasks: vec![TaskCapability::text("explain")],
        disclosure: common::disclosure(
            "Uses your own ChatGPT plan's Codex allowance. WordPerch and your household pay nothing.",
            "The passage goes to OpenAI through Codex under your ChatGPT account's data settings.",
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
        // The qualified model this route pins, or Codex's own choice by name (#202).
        models: Some(ModelDiscovery {
            source: ModelSource::Configured,
            models: Vec::new(),
        }),
        actions: Vec::new(),
    }
}

/// Synthetic tokens in Codex's sign-in file. None of them is real.
fn token(kind: &str) -> String {
    format!("synthetic-{kind}-{}", "5e".repeat(8))
}

fn auth() -> Vec<u8> {
    json!({"OPENAI_API_KEY": null, "tokens": {"id_token": token("id"), "access_token": token("access"),
        "refresh_token": token("refresh"), "account_id": "acct-5eed"}, "last_refresh": "2026-01-01T00:00:00Z"})
    .to_string()
    .into_bytes()
}

/// The stand-in Codex: how the next sign-in and Explain go, and whether `OpenAI` revoked every sign-in.
#[derive(Default)]
struct StandIn {
    ran: AtomicUsize,
    stall: AtomicBool,
    unground: AtomicBool,
    deny: AtomicBool,
    revoked: AtomicBool,
}

fn line(value: &Value) -> String {
    format!("{value}\n")
}

impl StandIn {
    /// The device prompt; the reader types the code at `OpenAI` a moment later, so Codex then ends.
    fn login(&self) -> Transcript {
        let exit = i64::from(self.deny.swap(false, Ordering::SeqCst));
        Transcript::new(exit)
            .stderr("Follow these steps to sign in with ChatGPT using device code authorization:\n")
            .stderr("1. Open this link in your browser and sign in to your account\n   https://auth.openai.com/codex/device\n")
            .stderr("2. Enter this one-time code (expires in 15 minutes)\n   WXYZ-5EED\n")
            .ends_after(Duration::from_millis(400))
    }

    fn exec(&self) -> Transcript {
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
        let message = json!({"meaning": MEANING, "evidence": evidence}).to_string();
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
            Some("exec") => Some(self.exec()),
            _ => None,
        }
    }
}

/// The real schema, with the readers the contract signs in.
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
    engine.engine.program(&image, Arc::clone(&stand_in) as Arc<dyn Program>);
    engine.engine.file("/profile/auth.json", &auth());
    let dir = tempfile::tempdir().unwrap();
    let aead = Arc::new(wordperch_crypto::tink::Keyset::generate().unwrap().aead().unwrap());
    let vault = Vault::new(database(dir.path()), Arc::new(move || Some(Arc::clone(&aead))));
    let times = Times {
        prompt: Duration::from_secs(5),
        sign_in: Duration::from_secs(5),
        run: Duration::from_secs(10),
        disconnect: Duration::from_secs(5),
    };
    let hosting = engine.hosting(&image, "codex", codex::VERSION, &"00".repeat(32));
    let codex = CodexProvider::new(hosting, vault, None, times);
    let route = codex.route_model().to_owned();
    // The model this server names: the qualified one, or Codex's own choice.
    let models = Arc::new(move |_| {
        let model = ModelInfo::new(&route, &wordperch_domain::kotlin::take(&route, 60));
        Box::pin(async move { Ok(vec![model]) }) as _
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

    /// `OpenAI` revokes every reader's sign-in at once, as the stand-in gives each the same synthetic account.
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
