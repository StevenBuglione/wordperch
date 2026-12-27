use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use wordperch_providers::claude::{self, ClaudeProvider, Times};
use wordperch_testkit::engine::{Program, Reaction, Transcript};
use wordperch_testkit::provider::adapter::Adapter;
use wordperch_testkit::provider::{
    AccountModel, Branding, Declaration, Destination, Execution, LaunchMode, ModelDiscovery, ModelSource, Provider,
    SignInMethod, Steer, Subject,
};

use super::common::{self, Bench, EVIDENCE, MEANING, PASSAGE, UNGROUNDED, command, fill, lock, volume};

const VERSION: &str = "2.1.337";
const URL: &str = "https://claude.ai/oauth/authorize?code=true&client_id=5eedc000-client&state=s";

fn good() -> String {
    format!("{}#{}", "5eedc0de".repeat(3), "57a7e".repeat(4))
}

fn refused() -> String {
    format!("{}#{}", "0dd0dd0d".repeat(3), "57a7e".repeat(4))
}

fn declaration() -> Declaration {
    let mut recipe = common::recipe(
        "claude",
        VERSION,
        &format!("https://downloads.claude.ai/claude-code-releases/{VERSION}/"),
        "e102f5752019657477a0f39f9c8eed2bab7bf99e6adbbe4be10f939a8990e282",
        LaunchMode::StreamJson,
    );
    recipe.egress = common::hosts(&[
        "anthropic.com",
        "*.anthropic.com",
        "claude.ai",
        "*.claude.ai",
        "claude.com",
        "*.claude.com",
    ]);
    recipe.sign_in = SignInMethod::PasteCode;
    Declaration {
        id: "claude".into(),
        label: "Claude".into(),
        execution: Execution::Harness,
        destination: Destination::Remote,
        recipient: "anthropic".into(),
        payer: "claude-plan".into(),
        account: AccountModel::ReaderSignIn,
        tasks: common::written_tasks(),
        disclosure: common::disclosure(
            "Counts against the reader's own Claude plan limits. WordPerch charges nothing.",
            "Your question and the passages it needs go to Anthropic, under your own Claude plan terms and settings.",
            "Runs the reader's or operator's own installation of Anthropic's Claude program. WordPerch does not redistribute it.",
            "Claude's own sign-in on claude.ai. WordPerch passes Claude's one-time code to Claude once and never keeps it.",
        ),
        recipe: Some(recipe),
        device_sign_in: None,
        hosts: Vec::new(),
        branding: Some(Branding {
            monogram: "CL".into(),
            site: Some("claude.ai".into()),
            via: None,
        }),
        models: Some(ModelDiscovery {
            source: ModelSource::Default,
            models: Vec::new(),
        }),
        actions: Vec::new(),
    }
}

#[derive(Default)]
struct StandIn {
    signed_in: Mutex<BTreeSet<String>>,
    explained: AtomicUsize,
    stall: AtomicBool,
    unground: AtomicBool,
}

fn events(model: &str, output: &Value) -> String {
    let lines = [
        json!({"type": "system", "subtype": "init", "session_id": "s-5eedc000", "model": model,
            "claude_code_version": VERSION, "tools": ["StructuredOutput"], "slash_commands": [], "skills": [],
            "mcp_servers": [{"name": "wordperch", "status": "connected"}], "apiKeySource": "none", "permissionMode": "dontAsk", "cwd": "/work", "plugins": []}),
        json!({"type": "assistant", "session_id": "s-5eedc000", "message": {"model": model, "content": [
            {"type": "tool_use", "id": "t1", "name": "StructuredOutput", "input": output}]}}),
        json!({"type": "result", "session_id": "s-5eedc000", "subtype": "success", "is_error": false,
            "permission_denials": [], "structured_output": output}),
    ];
    lines.iter().fold(String::new(), |mut out, l| {
        out.push_str(&l.to_string());
        out.push('\n');
        out
    })
}

fn answered(schema: &Value, evidence: &str) -> Value {
    if schema.pointer("/properties/answer").is_some() {
        return json!({"answer": format!("{MEANING} [1]")});
    }
    fill("", schema, evidence, "Elinor")
}

impl StandIn {
    fn explain(&self, arguments: &[String]) -> Transcript {
        if self.stall.swap(false, Ordering::SeqCst) {
            return Transcript::new(0).input().held();
        }
        self.explained.fetch_add(1, Ordering::SeqCst);
        let given = |wanted: &str| {
            arguments.windows(2).find_map(|w| match w {
                [flag, value] if flag == wanted => Some(value.as_str()),
                _ => None,
            })
        };
        let alias = given("--model").unwrap_or("haiku");
        let schema: Value = given("--json-schema")
            .and_then(|schema| serde_json::from_str(schema).ok())
            .unwrap_or_default();
        let evidence = if self.unground.swap(false, Ordering::SeqCst) {
            UNGROUNDED
        } else {
            EVIDENCE
        };
        Transcript::new(0)
            .input()
            .stdout(&events(&format!("claude-{alias}-4-5"), &answered(&schema, evidence)))
    }
}

impl Program for StandIn {
    fn start(&self, spec: &Value) -> Option<Transcript> {
        let arguments = command(spec);
        let volume = volume(spec).unwrap_or_default();
        let has = |word: &str| arguments.iter().any(|a| a == word);
        Some(if has("status") {
            let logged_in = lock(&self.signed_in).contains(&volume);
            let reply = json!({"loggedIn": logged_in, "authMethod": if logged_in { "claude.ai" } else { "none" },
                "apiProvider": "firstParty"});
            Transcript::new(0).stdout(&format!("{reply}\n"))
        } else if has("logout") {
            lock(&self.signed_in).remove(&volume);
            Transcript::new(0)
        } else if has("login") {
            Transcript::new(0)
                .stdout(&format!("If the browser didn't open, visit: {URL}\n"))
                .stdout("Paste code here if prompted > ")
                .input()
        } else if has("--print") && !lock(&self.signed_in).contains(&volume) {
            let refused = json!({"type": "result", "session_id": "s-5eedc000", "subtype": "success", "is_error": true,
                "result": "Failed to authenticate. API Error: 401"});
            Transcript::new(1).input().stdout(&format!("{refused}\n"))
        } else if has("--print") {
            self.explain(&arguments)
        } else {
            return None;
        })
    }

    fn read(&self, spec: &Value, line: &[u8]) -> Reaction {
        if !command(spec).iter().any(|a| a == "login") {
            return Reaction::default();
        }
        if String::from_utf8_lossy(line).trim() == good() {
            lock(&self.signed_in).insert(volume(spec).unwrap_or_default());
            Reaction::default().exit(0)
        } else {
            Reaction::default().exit(1)
        }
    }
}

struct ClaudeSubject {
    _engine: Bench,
    stand_in: Arc<StandIn>,
    provider: Adapter<ClaudeProvider>,
}

pub(crate) async fn open() -> Arc<dyn Subject> {
    let engine = common::engine().await;
    let program = "c1".repeat(32);
    engine.engine.image(
        "wp/claude:test",
        json!({"dev.wordperch.harness": "claude", claude::LABEL: program, claude::LAUNCH_LABEL: "1a".repeat(32)}),
    );
    let image = common::id("wp/claude:test");
    let stand_in = Arc::new(StandIn::default());
    engine.engine.program(&image, Arc::<StandIn>::clone(&stand_in));
    let times = Times {
        status: Duration::from_secs(5),
        early: Duration::from_secs(3),
        sign_out: Duration::from_secs(5),
        address: Duration::from_secs(5),
        submit: Duration::from_secs(5),
        answer: Duration::from_secs(10),
    };
    let provider = ClaudeProvider::new(engine.hosting(&image, "claude", VERSION, &program), times);
    let provider = Adapter::new(
        provider,
        declaration(),
        Arc::new(|_| Box::pin(async { Ok(Vec::new()) })),
    );
    Arc::new(ClaudeSubject {
        _engine: engine,
        stand_in,
        provider,
    })
}

impl Subject for ClaudeSubject {
    fn provider(&self) -> &dyn Provider {
        &self.provider
    }

    fn passage(&self) -> &str {
        PASSAGE
    }

    fn good_code(&self) -> Option<String> {
        Some(good())
    }

    fn refused_code(&self) -> Option<String> {
        Some(refused())
    }

    fn stall_next_run(&self) {
        self.stand_in.stall.store(true, Ordering::SeqCst);
    }

    fn stalled(&self) -> bool {
        !self.stand_in.stall.load(Ordering::SeqCst)
    }

    fn sent(&self) -> Option<usize> {
        Some(self.stand_in.explained.load(Ordering::SeqCst))
    }

    fn unground_next_answer(&self) -> bool {
        self.stand_in.unground.store(true, Ordering::SeqCst);
        true
    }

    fn revoke(&self, _reader: &str) -> bool {
        lock(&self.stand_in.signed_in).clear();
        true
    }

    fn waived(&self) -> Vec<(Steer, &'static str)> {
        vec![
            (
                Steer::Limited,
                "Claude Code picks its model inside the program, which reports no output limit before a task starts",
            ),
            (
                Steer::Interrupted,
                "the stand-in program can't cut a task short in the middle; a stalled one is cancelled instead",
            ),
        ]
    }
}
