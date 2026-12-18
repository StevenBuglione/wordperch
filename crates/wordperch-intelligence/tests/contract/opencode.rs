//! Readers' OpenRouter keys through OpenCode (Kotlin `OpenCodeProviderContractTest`) on the fake engine, with the
//! stand-in OpenRouter on the loopback. A stand-in relay logs the one completion it forwarded, OpenRouter keeps the
//! matching record, and a stand-in OpenCode answers the prompt over ACP in the format the relay was told to hold it to.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use regex::Regex;
use serde_json::{Map, Value, json};
use wordperch_intelligence::providers::opencode::{self, OpenCodeProvider};
use wordperch_intelligence::providers::router::{Decimal, OpenRouter, Reconciliation, Retention, RouterRoute};
use wordperch_testkit::engine::{Program, Reaction, Transcript};
use wordperch_testkit::provider::adapter::Adapter;
use wordperch_testkit::provider::{
    AccountModel, Branding, Declaration, Destination, Execution, LaunchMode, ModelDiscovery, ModelInfo, ModelSource,
    Provider, SignInMethod, Steer, Subject, TaskCapability,
};

use super::common::{self, Bench, EVIDENCE, MEANING, PASSAGE, UNGROUNDED, command, lock};
use crate::support::keys::Keys;
use crate::support::router::{self, MODEL, Router};

const OPENCODE: &str = "wp/opencode:test";
static SUBJECT: LazyLock<Regex> = LazyLock::new(|| Regex::new("Subject: (.+)").unwrap());
const RELAY: &str = "wp/relay:test";

/// `OpenCodeProvider.DECLARATION`, restated.
fn declaration() -> Declaration {
    let mut recipe = common::recipe(
        "opencode",
        opencode::VERSION,
        "https://github.com/anomalyco/opencode/releases/download/v2.5.1/opencode-linux-x64.tar.gz",
        "44fb9fb3de611c98ea42a1f5b5fc016952044f69afafd392b86f867b64291def",
        LaunchMode::Acp,
    );
    recipe.egress = common::hosts(&["openrouter.ai"]);
    recipe.sign_in = SignInMethod::PasteCode;
    let tasks = ["explain", "ask", "recap", "quiz", "xray", "word"].map(|task| TaskCapability {
        prose: task == "ask",
        ..TaskCapability::text(task)
    });
    Declaration {
        id: "openrouter".into(),
        label: "OpenRouter".into(),
        execution: Execution::Harness,
        destination: Destination::Remote,
        recipient: "openrouter".into(),
        payer: "personal-credits".into(),
        account: AccountModel::ReaderKey,
        tasks: tasks.to_vec(),
        disclosure: common::disclosure(
            "With Free models only on, WordPerch checks that the endpoint's every price is zero before sending. \
             Turned off, a zero-retention endpoint answers from your own credits, within the limits you set. A key \
             without a credit limit is refused.",
            "The passages go through OpenCode to OpenRouter and the one endpoint WordPerch names. Your key stays in \
             your vault on this server and never enters OpenCode.",
            "OpenRouter's terms and the model provider's terms apply to your account and its use. OpenCode runs \
             unmodified.",
            "Create a key with a credit limit on OpenRouter and paste it here. Removing it here doesn't disable it on \
             OpenRouter: do that on OpenRouter's keys page.",
        ),
        recipe: Some(recipe),
        device_sign_in: None,
        hosts: Vec::new(),
        branding: Some(Branding {
            monogram: "OR".into(),
            site: Some("openrouter.ai".into()),
            via: Some("OpenCode".into()),
        }),
        // One model per session, the one this reader's route names (#160).
        models: Some(ModelDiscovery {
            source: ModelSource::Configured,
            models: Vec::new(),
        }),
        actions: Vec::new(),
    }
}

/// The stand-in relay and OpenCode, and how the next completion goes.
struct StandIn {
    router: Arc<Router>,
    /// The request body the relay holds the current completion to: its format's JSON schema.
    body: Mutex<Value>,
    generations: AtomicUsize,
    /// Prompts that reached the "model".
    prompted: AtomicUsize,
    stall: AtomicBool,
    stalling: AtomicBool,
    unground: AtomicBool,
    interrupt: AtomicBool,
}

fn line(value: &Value) -> String {
    format!("{value}\n")
}

fn reply(id: &Value, result: &Value) -> String {
    line(&json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

impl StandIn {
    /// The relay: it reads the key, starts, and logs the one completion it forwarded, which OpenRouter records.
    fn relay(&self, spec: &Value) -> Transcript {
        let arguments = command(spec);
        let body = arguments.windows(2).find(|w| w[0] == "-body").map(|w| w[1].clone());
        *lock(&self.body) = body.and_then(|b| serde_json::from_str(&b).ok()).unwrap_or_default();
        let n = self.generations.fetch_add(1, Ordering::SeqCst);
        let id = format!("gen-1766000000-5eed{n:012}");
        let outcome = if self.interrupt.swap(false, Ordering::SeqCst) {
            "interrupted"
        } else {
            "complete"
        };
        let logged = json!({"method": "POST", "path": "/api/v1/chat/completions", "decision": "allow", "status": 200,
            "generation": id, "outcome": outcome, "usage": {"prompt_tokens": 120, "completion_tokens": 30, "cost": 0}});
        self.router.fix(
            &format!("/generation?id={id}"),
            200,
            &router::record(&id, MODEL, 120, 30, "0"),
        );
        Transcript::new(0)
            .input()
            .stdout(&line(&json!({"event": "start", "listen": ":8080"})))
            .stdout(&line(&logged))
            .on_stop(&line(&json!({"event": "drained"})))
            .held()
    }

    /// OpenCode over ACP: it answers initialize and session/new, then reads the prompt.
    fn agent(&self) -> Transcript {
        let pinned = format!("wordperch/{MODEL}");
        let session = json!({"sessionId": "ses_5eed", "configOptions": [{"id": "model", "category": "model",
            "currentValue": pinned, "options": [{"value": pinned, "name": pinned}]}]});
        let stalling = self.stall.swap(false, Ordering::SeqCst);
        self.stalling.store(stalling, Ordering::SeqCst);
        let transcript = Transcript::new(0)
            .input()
            .stdout(&reply(&json!(0), &json!({"protocolVersion": 1})))
            .input()
            .stdout(&reply(&json!(1), &session))
            .input();
        if stalling { transcript.held() } else { transcript }
    }

    /// The model's reply to `prompt`, in the format the relay was given.
    fn answer(&self, prompt: &str) -> String {
        let evidence = if self.unground.swap(false, Ordering::SeqCst) {
            UNGROUNDED
        } else {
            EVIDENCE
        };
        let body = lock(&self.body).clone();
        let schema = &body["response_format"]["json_schema"]["schema"];
        if schema.is_null() {
            // A prose answer, citing the passage by its number.
            return format!("{MEANING} [1]");
        }
        let subject = SUBJECT
            .captures(prompt)
            .map_or("", |c| c.get(1).map_or("", |m| m.as_str()));
        fill("", schema, evidence, subject.trim()).to_string()
    }
}

/// A value that follows `schema`: quotes copied from the passage, the subject named as asked, the first passage.
fn fill(name: &str, schema: &Value, evidence: &str, subject: &str) -> Value {
    if let Some(first) = schema["enum"].as_array().and_then(|e| e.first()) {
        return first.clone();
    }
    match schema["type"].as_str() {
        Some("object") => {
            let properties = schema["properties"].as_object().cloned().unwrap_or_default();
            let filled: Map<String, Value> = properties
                .iter()
                .map(|(key, field)| (key.clone(), fill(key, field, evidence, subject)))
                .collect();
            Value::Object(filled)
        }
        Some("array") => json!([fill(name, &schema["items"], evidence, subject)]),
        _ => json!(match name {
            "evidence" | "quote" => evidence,
            "name" => subject,
            "prompt" => "Where does Elinor go at dawn?",
            "label" => "At the harbour",
            "partOfSpeech" => "verb",
            "translation" | "sentence" | "subtitle" => "",
            "facts" => "She goes at dawn.",
            "followUps" => "Why alone?",
            _ => MEANING,
        }),
    }
}

impl Program for StandIn {
    fn start(&self, spec: &Value) -> Option<Transcript> {
        match spec["Image"].as_str() {
            Some(image) if image == common::id(RELAY) => Some(self.relay(spec)),
            Some(image) if image == common::id(OPENCODE) && command(spec) == ["acp"] => Some(self.agent()),
            _ => None,
        }
    }

    fn read(&self, _spec: &Value, line: &[u8]) -> Reaction {
        let Ok(message) = serde_json::from_slice::<Value>(line) else {
            return Reaction::default();
        };
        if message["method"] != "session/prompt" || self.stalling.load(Ordering::SeqCst) {
            return Reaction::default();
        }
        self.prompted.fetch_add(1, Ordering::SeqCst);
        let prompt = message["params"]["prompt"][0]["text"].as_str().unwrap_or_default();
        let chunk = json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "ses_5eed",
            "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": self.answer(prompt)}}}});
        Reaction::default()
            .stdout(&self::line(&chunk))
            .stdout(&reply(&message["id"], &json!({"stopReason": "end_turn"})))
    }
}

struct OpenCodeSubject {
    _engine: Bench,
    stand_in: Arc<StandIn>,
    provider: Adapter<OpenCodeProvider>,
}

pub(crate) async fn open() -> Arc<dyn Subject> {
    let engine = common::engine().await;
    engine
        .engine
        .image(OPENCODE, json!({"dev.wordperch.harness": "opencode"}));
    engine.engine.image(RELAY, json!({}));
    let router = Arc::new(Router::start().await);
    let stand_in = Arc::new(StandIn {
        router: Arc::clone(&router),
        body: Mutex::default(),
        generations: AtomicUsize::new(0),
        prompted: AtomicUsize::new(0),
        stall: AtomicBool::new(false),
        stalling: AtomicBool::new(false),
        unground: AtomicBool::new(false),
        interrupt: AtomicBool::new(false),
    });
    for image in [OPENCODE, RELAY] {
        engine
            .engine
            .program(&common::id(image), Arc::clone(&stand_in) as Arc<dyn Program>);
    }
    let route = RouterRoute::new(
        MODEL,
        "synthetic",
        Decimal::parse("0.01").unwrap(),
        Retention::FreeSample,
    )
    .unwrap();
    let quick = Reconciliation {
        reads: 3,
        pause: Duration::from_millis(20),
    };
    let keys = Arc::new(Keys::default());
    let openrouter = OpenRouter::new(keys, route, &router.base, true).reconciliation(quick);
    let hosting = engine.hosting(&common::id(OPENCODE), "opencode", opencode::VERSION, &"00".repeat(32));
    let relay = Arc::new(|| Box::pin(async { Ok(common::id(RELAY)) }) as _);
    let provider = OpenCodeProvider::new(openrouter, hosting, relay, None).seconds(10);
    // The one model this reader's route names.
    let models = Arc::new(|_| Box::pin(async { Ok(vec![ModelInfo::new(MODEL, "Lantern small (free)")]) }) as _);
    Arc::new(OpenCodeSubject {
        _engine: engine,
        stand_in,
        provider: Adapter::new(provider, declaration(), models),
    })
}

impl Subject for OpenCodeSubject {
    fn provider(&self) -> &dyn Provider {
        &self.provider
    }

    fn passage(&self) -> &str {
        PASSAGE
    }

    fn good_code(&self) -> Option<String> {
        Some(router::good())
    }

    fn refused_code(&self) -> Option<String> {
        Some(router::refused())
    }

    fn stall_next_run(&self) {
        self.stand_in.stall.store(true, Ordering::SeqCst);
    }

    fn stalled(&self) -> bool {
        !self.stand_in.stall.load(Ordering::SeqCst)
    }

    fn sent(&self) -> Option<usize> {
        Some(self.stand_in.prompted.load(Ordering::SeqCst))
    }

    fn unground_next_answer(&self) -> bool {
        self.stand_in.unground.store(true, Ordering::SeqCst);
        true
    }

    /// An endpoint without structured outputs can't write any format, so nothing is sent.
    fn limit_upstream(&self) -> bool {
        let mut endpoints = router::endpoints(MODEL);
        endpoints["data"]["endpoints"][0]["supported_parameters"] =
            json!(["max_tokens", "temperature", "response_format"]);
        self.stand_in
            .router
            .fix(&format!("/models/{MODEL}/endpoints"), 200, &endpoints);
        true
    }

    fn interrupt_next_answer(&self) -> bool {
        self.stand_in.interrupt.store(true, Ordering::SeqCst);
        true
    }

    /// The stand-in gives every reader the same synthetic key, so revoking it at "OpenRouter" revokes it for all.
    fn revoke(&self, _reader: &str) -> bool {
        let gone = json!({"error": {"code": 401, "message": "User not found."}});
        self.stand_in.router.fix("/key", 401, &gone);
        true
    }

    fn secrets(&self) -> Vec<String> {
        vec![router::good(), router::other()]
    }

    fn configured_hosts(&self) -> Vec<String> {
        vec!["127.0.0.1".into()]
    }

    fn waived(&self) -> Vec<(Steer, &'static str)> {
        Vec::new()
    }
}
