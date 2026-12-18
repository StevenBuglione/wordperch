//! Each reader's Claude plan (Kotlin `ClaudeTest`, `ClaudeReadersTest`, `AgentClaudeTest`, `ClaudeCredentialsTest`)
//! on the testkit's fake engine: no program runs, no engine or Anthropic host is contacted, and every sign-in, code
//! and token is synthetic. Containers replay scripted transcripts.

#![allow(clippy::unwrap_used, reason = "tests stop at the first failure")]

mod support {
    pub(crate) mod store;
}

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt as _;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use serde_json::{Value, json};
use sha2::Digest as _;
use wordperch_agents::discovery::{self, EngineStatus};
use wordperch_agents::images::{ImageFacts, ProgramSource};
use wordperch_agents::runs::AgentRuns;
use wordperch_agents::runtime::AgentRuntime;
use wordperch_intelligence::providers::claude::BinaryRefusal::{
    Missing, NotAFile, Patched, SharedWrite, Unknown, Wrapper,
};
use wordperch_intelligence::providers::claude::{
    self, ClaudeAccount, ClaudeContainers, ClaudeModel, ClaudeProblem, ClaudeProvider, CredentialsReport, Program,
    Times,
};
use wordperch_intelligence::providers::hosting::Hosting;
use wordperch_intelligence::providers::readers::ReaderProviders;
use wordperch_intelligence::providers::{
    AccountProvider, AccountStatus, Disconnection, Draft, Identity, Problem, Surface, TaskRequest,
};
use wordperch_testkit::engine::{FakeEngine, Kind, Transcript};

const PASSAGE: &str = "Elinor walked to the harbour at dawn because the letter asked her to come alone.";
const VERSION: &str = "2.1.337";
const URL: &str = "https://claude.ai/oauth/authorize?code=true&client_id=5eedc000-client&state=s";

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

fn program_sha() -> String {
    "c1".repeat(32)
}

/// A one-time code in Claude's shape. Not a real one.
fn code() -> String {
    format!("{}#{}", "5eedc0de".repeat(3), "57a7e".repeat(4))
}

fn secret(kind: &str) -> String {
    format!("synthetic-{kind}-{}", "5e".repeat(12))
}

/// A synthetic sign-in file in Claude's shape.
fn credentials(access: &str) -> String {
    json!({"claudeAiOauth": {"accessToken": access, "refreshToken": secret("refresh"), "expiresAt": 1_700_000_000_000_i64,
        "scopes": ["user:inference", "user:profile"], "subscriptionType": "max", "rateLimitTier": null}})
    .to_string()
}

struct World {
    _dir: tempfile::TempDir,
    engine: FakeEngine,
    runtime: AgentRuntime,
    runs: Arc<AgentRuns>,
    hosting: Hosting,
    image: String,
    prepare: String,
}

async fn world() -> World {
    let dir = tempfile::tempdir().unwrap();
    let engine = FakeEngine::start(Kind::Podman, dir.path()).unwrap();
    let places = discovery::candidates(Some(dir.path()))[..2].to_vec();
    let status = discovery::detect(&places, false, discovery::current_uid()).await;
    assert!(matches!(status, EngineStatus::Ready { .. }), "{status:?}");
    let runtime = AgentRuntime::new(status, &[7u8; 32]).unwrap();
    engine.image(
        "wp/claude:test",
        json!({"dev.wordperch.harness": "claude", claude::LABEL: program_sha(), claude::LAUNCH_LABEL: "1a".repeat(32)}),
    );
    engine.image("wp/prepare:test", json!({}));
    let (image, prepare) = (id("wp/claude:test"), id("wp/prepare:test"));
    let runs = Arc::new(AgentRuns::default());
    let facts = ImageFacts {
        image: image.clone(),
        program: "claude".into(),
        version: VERSION.into(),
        revision: "r".into(),
        sha256: program_sha(),
    };
    let prepared = prepare.clone();
    let hosting = Hosting {
        runtime: Some(runtime.clone()),
        verified: Arc::new(move |_| {
            let facts = facts.clone();
            Box::pin(async move { Ok(facts) })
        }),
        proxy: Arc::new(|_| Box::pin(async { Ok("http://10.89.0.2:3128".to_owned()) })),
        prepare: Arc::new(move || {
            let prepare = prepared.clone();
            Box::pin(async move { Ok(prepare) })
        }),
        runs: Arc::clone(&runs),
    };
    World {
        _dir: dir,
        engine,
        runtime,
        runs,
        hosting,
        image,
        prepare,
    }
}

fn quick() -> Times {
    Times {
        status: Duration::from_secs(5),
        sign_out: Duration::from_secs(5),
        address: Duration::from_secs(5),
        submit: Duration::from_secs(5),
        explain: Duration::from_secs(5),
    }
}

impl World {
    fn provider(&self) -> ClaudeProvider {
        ClaudeProvider::new(self.hosting.clone(), quick())
    }

    async fn volume(&self, reader: &str) -> String {
        self.runtime.volume("claude", reader, &self.prepare).await.unwrap()
    }

    fn status(&self, logged_in: bool, method: &str) {
        let reply = json!({"loggedIn": logged_in, "authMethod": method, "apiProvider": "firstParty",
            "email": "reader@example.invalid", "orgName": "Synthetic"});
        self.engine
            .queue(&self.image, Transcript::new(0).stdout(&format!("{reply}\n")));
    }

    fn ledger(&self) -> Vec<(String, String, Option<String>)> {
        self.runs
            .last("claude")
            .into_iter()
            .map(|r| (r.kind, r.outcome, r.reason))
            .collect()
    }

    /// Every container settings body, as one text.
    fn created(&self) -> String {
        Value::Array(self.engine.created()).to_string()
    }

    /// The created containers for the Claude image, oldest first.
    fn claude_runs(&self) -> Vec<Value> {
        self.engine
            .created()
            .into_iter()
            .filter(|c| c["Image"] == self.image.as_str() && c["Cmd"].as_array().is_some_and(|a| !a.is_empty()))
            .collect()
    }
}

fn events(model: &str, output: &Value) -> String {
    let init = json!({"type": "system", "subtype": "init", "session_id": "s-5eedc000", "model": model,
        "claude_code_version": VERSION, "tools": ["StructuredOutput"], "slash_commands": [], "skills": [],
        "mcp_servers": [], "apiKeySource": "none", "permissionMode": "dontAsk", "cwd": "/work",
        "plugins": [{"name": "core", "path": "builtin"}]});
    [
        json!({"type": "system", "subtype": "status"}),
        init,
        json!({"type": "assistant", "session_id": "s-5eedc000", "message": {"model": model, "content": [
            {"type": "thinking", "thinking": "reading"},
            {"type": "tool_use", "id": "t1", "name": "StructuredOutput", "input": output}]}}),
        json!({"type": "user", "session_id": "s-5eedc000", "message": {"content": [{"type": "tool_result", "tool_use_id": "t1"}]}}),
        json!({"type": "rate_limit_event", "session_id": "s-5eedc000"}),
        json!({"type": "result", "session_id": "s-5eedc000", "subtype": "success", "is_error": false,
            "permission_denials": [], "structured_output": output}),
    ]
    .iter()
    .fold(String::new(), |mut out, e| {
        out.push_str(&e.to_string());
        out.push('\n');
        out
    })
}

fn grounded() -> Value {
    json!({"meaning": "Elinor goes to the harbour early, as the letter told her to.", "evidence": "walked to the harbour at dawn"})
}

fn replace_line(stream: &str, index: usize, line: &Value) -> String {
    let mut lines: Vec<String> = stream.lines().map(str::to_owned).collect();
    lines[index] = line.to_string();
    lines.join("\n")
}

#[test]
fn the_event_stream_gives_one_isolated_grounded_answer() {
    let haiku = ClaudeModel::Haiku;
    let good = events("claude-haiku-4-5", &grounded());
    let read = claude::answer(&good, PASSAGE, VERSION, haiku, "/work").unwrap();
    assert_eq!(read.evidence, "walked to the harbour at dawn");
    let failed = |stream: &str| {
        claude::answer(stream, PASSAGE, VERSION, haiku, "/work")
            .unwrap_err()
            .problem
    };
    assert_eq!(failed(&events("claude-sonnet-4-5", &grounded())), ClaudeProblem::Model);
    assert_eq!(
        claude::answer(&good, PASSAGE, "2.0.0", haiku, "/work")
            .unwrap_err()
            .problem,
        ClaudeProblem::Isolation
    );
    let mut tools: Value = serde_json::from_str(good.lines().nth(1).unwrap()).unwrap();
    tools["tools"] = json!(["StructuredOutput", "Bash"]);
    assert_eq!(failed(&replace_line(&good, 1, &tools)), ClaudeProblem::Isolation);
    let bash = json!({"type": "assistant", "session_id": "s-5eedc000", "message": {"model": "claude-haiku-4-5",
        "content": [{"type": "tool_use", "id": "t2", "name": "Bash"}]}});
    assert_eq!(failed(&replace_line(&good, 2, &bash)), ClaudeProblem::Isolation);
    let synthetic = json!({"type": "assistant", "session_id": "s-5eedc000", "message": {"model": "<synthetic>"}});
    assert_eq!(failed(&replace_line(&good, 2, &synthetic)), ClaudeProblem::SignedOut);
    let hook = json!({"type": "system", "subtype": "hook_started"});
    assert_eq!(failed(&replace_line(&good, 0, &hook)), ClaudeProblem::Isolation);
    let early = good.lines().skip(5).collect::<Vec<_>>().join("\n");
    assert_eq!(failed(&early), ClaudeProblem::Isolation);
    let ungrounded =
        json!({"meaning": "Elinor goes to the harbour early, as she was told.", "evidence": "rode to the harbour"});
    assert_eq!(
        failed(&events("claude-haiku-4-5", &ungrounded)),
        ClaudeProblem::Evidence
    );
    assert_eq!(
        failed(&format!("{good}\n{{\"type\":\"result\"}}")),
        ClaudeProblem::Response
    );
    assert_eq!(failed("not json"), ClaudeProblem::Response);
    assert_eq!(failed(""), ClaudeProblem::Response);
}

#[test]
fn codes_addresses_and_transcripts_never_carry_a_secret() {
    assert!(claude::valid_code(&code()));
    assert!(!claude::valid_code("short"));
    assert!(!claude::valid_code("has a space in it"));
    assert_eq!(
        claude::clean_code(&format!(" \u{1b}[200~{}\u{1b}[201~\n", code())),
        code()
    );
    let described = claude::describe_code("ab\u{3}cd é f");
    assert_eq!(
        described,
        "9 characters, control characters, perhaps from Ctrl+V in a terminal, spaces, non-ASCII characters"
    );
    assert!(claude::valid_authorize_url(URL));
    for bad in [
        "https://claude.ai/oauth/authorize?",
        "https://claude.ai:443/oauth/authorize?x=1",
        "https://user@claude.ai/oauth/authorize?x=1",
        "https://claude.ai.example/oauth/authorize?x=1",
        "http://claude.ai/oauth/authorize?x=1",
        "https://claude.ai/oauth/authorize?x=1#f",
        "https://claude.ai/oauth/authorize?x=<1>",
        "https://claude.ai/oauth/authorize?x=%zz",
    ] {
        assert!(!claude::valid_authorize_url(bad), "{bad}");
    }
    let redacted = claude::redact(&format!("\u{1b}[31mOpen {URL} then paste {}\u{1b}[0m", code()));
    assert_eq!(redacted, "Open … then paste …");
    assert!(!redacted.contains("5eedc0de"));
}

#[test]
fn only_a_claude_sign_in_for_the_same_account_is_written_back() {
    let good = credentials(&secret("access"));
    assert!(claude::expected(&good));
    assert!(!claude::expected(
        r#"{"claudeAiOauth": {"accessToken": "a", "refreshToken": "r"}}"#
    ));
    assert!(!claude::expected(
        &json!({"claudeAiOauth": {"accessToken": "a", "refreshToken": "r", "expiresAt": "soon"}}).to_string()
    ));
    assert!(!claude::expected(
        &json!({"claudeAiOauth": {"accessToken": "a", "refreshToken": "r", "expiresAt": 1, "apiKey": "x"}}).to_string()
    ));
    assert!(!claude::expected(&json!({"claudeAiOauth": {}, "other": 1}).to_string()));
    let report = |from: &str, account: &str, copy: &str, credentials: &str| {
        let body = json!({"from": from, "credentials": credentials, "account": account, "copyAccount": copy});
        CredentialsReport::parse(&base64::engine::general_purpose::STANDARD_NO_PAD.encode(body.to_string())).unwrap()
    };
    let sha = "ab".repeat(32);
    assert_eq!(report(&sha, "acct", "acct", &good).problem(), None);
    assert_eq!(
        report("", "acct", "acct", &good).problem(),
        Some("The run started without a sign-in")
    );
    assert_eq!(
        report(&sha, "acct", "other", &good).problem(),
        Some("The refreshed sign-in belongs to another account")
    );
    assert_eq!(
        report(&sha, "acct", "acct", "{}").problem(),
        Some("The refreshed sign-in is not in the expected shape")
    );
    assert_eq!(
        format!("{:?}", report(&sha, "acct", "acct", &good)),
        "CredentialsReport(redacted)"
    );
    assert!(CredentialsReport::parse("%%%").is_none());
}

#[test]
fn the_process_boundary_is_fixed() {
    let explain = claude::explain_arguments(ClaudeModel::Sonnet);
    assert_eq!(explain[0], "--print");
    assert!(explain.windows(2).any(|w| w == ["--model", "sonnet"]));
    assert!(explain.windows(2).any(|w| w == ["--tools", ""]));
    assert_eq!(claude::kind(&explain), "explain");
    assert_eq!(claude::kind(&claude::status_arguments()), "status");
    assert_eq!(claude::kind(&claude::sign_in_arguments()), "sign_in");
    assert_eq!(claude::kind(&claude::sign_out_arguments()), "sign_out");
    assert_eq!(claude::kind(&["--version".to_owned()]), "other");
    assert!(claude::writes(&claude::sign_out_arguments()) && !claude::writes(&claude::status_arguments()));
    assert_eq!(claude::environment()["CLAUDE_CONFIG_DIR"], "/profile");
    assert_eq!(ClaudeModel::of("opus"), Some(ClaudeModel::Opus));
    assert_eq!(ClaudeModel::of("gpt"), None);
    assert_eq!(ClaudeProvider::models().len(), 3);
    assert_eq!(
        claude::schema(),
        r#"{"type":"object","properties":{"meaning":{"type":"string","minLength":12,"maxLength":320},"evidence":{"type":"string","minLength":4,"maxLength":120}},"required":["meaning","evidence"],"additionalProperties":false}"#
    );
}

#[tokio::test]
async fn status_reads_only_the_account_category() {
    let world = world().await;
    let provider = world.provider();
    assert_eq!(provider.status("ann").await, Ok(AccountStatus::SignedOut));
    assert!(
        world.claude_runs().is_empty(),
        "nothing runs for a reader without a volume"
    );
    world.volume("ann").await;
    world.status(true, "claude.ai");
    assert_eq!(provider.status("ann").await, Ok(AccountStatus::Connected));
    world.status(true, "console");
    assert_eq!(provider.status("ann").await, Ok(AccountStatus::OtherAccount));
    world.status(false, "none");
    assert_eq!(provider.status("ann").await, Ok(AccountStatus::SignedOut));
    let run = &world.claude_runs()[0];
    assert_eq!(run["Entrypoint"], json!([claude::LAUNCH, "run"]));
    assert_eq!(run["Cmd"], json!(["auth", "status", "--json"]));
    assert!(run["Env"].to_string().contains(claude::NONCE));
    assert_eq!(run["HostConfig"]["Mounts"][0]["ReadOnly"], true);
    assert!(!world.created().contains("reader@example.invalid"));
    let kinds: Vec<_> = world.ledger().into_iter().map(|(k, o, _)| (k, o)).collect();
    assert!(kinds.iter().all(|(k, _)| k == "status"), "{kinds:?}");
}

fn login(stderr: &str, exit: i64) -> Transcript {
    Transcript::new(exit)
        .stdout("Opening browser to sign in…\n")
        .stdout(&format!("If the browser didn't open, visit: {URL}\n"))
        .stdout("Paste code here if prompted > ")
        .input()
        .stderr(stderr)
}

#[tokio::test]
async fn a_pasted_code_reaches_only_claudes_own_login() {
    let world = world().await;
    let readers = ReaderProviders::new(Arc::new(world.provider()), Identity::Claude);
    world.engine.queue(&world.image, login("", 0));
    world.status(true, "claude.ai");
    let pending = readers.begin("ann", Surface::Phone).await.unwrap();
    assert_eq!(pending.authorize_url, URL);
    assert_eq!(pending.domain, "claude.ai");
    let misshapen = readers.complete("ann", Surface::Phone, &pending.id, "ab cd").await;
    assert_eq!(misshapen.unwrap_err().to_string(), "claude_sign_in_code_format");
    let pasted = format!("  {}\n", code());
    let connected = readers.complete("ann", Surface::Phone, &pending.id, &pasted).await;
    assert_eq!(connected.unwrap(), AccountStatus::Connected);
    let inputs = world.engine.inputs();
    assert_eq!(inputs[0].command, ["auth", "login", "--claudeai"]);
    assert_eq!(inputs[0].bytes, format!("{}\n", code()).into_bytes());
    let login = &world.claude_runs()[0];
    assert_eq!(login["Entrypoint"], json!([claude::BINARY]));
    assert_eq!(login["HostConfig"]["Mounts"][0]["ReadOnly"], false);
    assert!(
        !world.created().contains(&code()),
        "the code goes only to standard input"
    );
    let ledger = format!("{:?}", world.ledger());
    assert!(ledger.contains("sign_in") && !ledger.contains("5eedc0de"));
    let used = readers.complete("ann", Surface::Phone, &pending.id, &code()).await;
    assert_eq!(used.unwrap_err().to_string(), "claude_sign_in_invalid");
}

#[tokio::test]
async fn a_refused_sign_in_says_why_without_the_code() {
    let world = world().await;
    let provider = world.provider();
    let said = format!("Error: invalid code {}\n", code());
    world.engine.queue(&world.image, login(&said, 1));
    let sign_in = provider.begin_sign_in("ann").await.unwrap();
    let code = sign_in.prepare(&code()).unwrap();
    let refused = sign_in.submit(code.clone()).await.unwrap_err();
    assert_eq!(refused.problem, Problem::SignInFailed);
    let detail = refused.detail.unwrap();
    assert!(detail.starts_with("Claude exited with code 1"), "{detail}");
    assert!(detail.contains(" / Error: invalid code …"), "{detail}");
    assert!(!detail.contains(&code) && !detail.contains("5eedc0de"));
    world.engine.queue(
        &world.image,
        Transcript::new(1).stderr("Error: no TTY and no browser\n"),
    );
    let quiet = provider.begin_sign_in("ann").await.err().unwrap();
    assert_eq!(quiet.problem, Problem::SignInFailed);
    assert_eq!(
        quiet.detail.as_deref(),
        Some("Claude printed no claude.ai sign-in address within 5 s. Claude said: Error: no TTY and no browser")
    );
}

#[tokio::test]
async fn explain_returns_a_grounded_answer_from_the_readers_plan() {
    let world = world().await;
    let provider = world.provider();
    world.volume("ann").await;
    world.status(true, "claude.ai");
    world.engine.queue(
        &world.image,
        Transcript::new(0)
            .input()
            .stdout(&events("claude-sonnet-4-5", &grounded())),
    );
    let mut request = TaskRequest::new("ann", "explain", vec![PASSAGE.to_owned()]);
    request.model = Some("sonnet".to_owned());
    let result = provider.run(request).await.unwrap();
    assert_eq!(
        result.draft,
        Draft::Explanation {
            meaning: "Elinor goes to the harbour early, as the letter told her to.".into(),
            evidence: "walked to the harbour at dawn".into(),
        }
    );
    let explain = world.engine.inputs().last().cloned().unwrap();
    assert_eq!(
        explain.bytes,
        PASSAGE.as_bytes(),
        "the passage goes only to standard input"
    );
    assert!(!world.created().contains("Elinor"));
    let last = world.claude_runs().last().cloned().unwrap();
    assert!(last["Cmd"].as_array().unwrap().iter().any(|a| a == "sonnet"));
    let mut picked = TaskRequest::new("ann", "explain", vec![PASSAGE.to_owned()]);
    picked.model = Some("gpt-4".to_owned());
    assert_eq!(provider.run(picked).await.unwrap_err().problem, Problem::Unsupported);
    let ask = TaskRequest::new("ann", "ask", vec![PASSAGE.to_owned()]);
    assert_eq!(provider.run(ask).await.unwrap_err().problem, Problem::Unsupported);
    let bob = TaskRequest::new("bob", "explain", vec![PASSAGE.to_owned()]);
    assert_eq!(provider.run(bob).await.unwrap_err().problem, Problem::SignedOut);
    world.status(true, "console");
    let other = TaskRequest::new("ann", "explain", vec![PASSAGE.to_owned()]);
    assert_eq!(provider.run(other).await.unwrap_err().problem, Problem::Account);
    world.status(true, "claude.ai");
    let ungrounded = json!({"meaning": "Elinor goes to the harbour early, as she was told.", "evidence": "rode away"});
    world.engine.queue(
        &world.image,
        Transcript::new(0).stdout(&events("claude-haiku-4-5", &ungrounded)),
    );
    let failed = provider
        .run(TaskRequest::new("ann", "explain", vec![PASSAGE.to_owned()]))
        .await
        .unwrap_err();
    assert_eq!(failed.problem, Problem::Failed);
    let kinds: Vec<String> = world.ledger().into_iter().map(|(k, _, _)| k).collect();
    assert!(kinds.contains(&"explain".to_owned()) && kinds.contains(&"status".to_owned()));
}

#[tokio::test]
async fn a_stopped_explain_kills_its_container() {
    let world = world().await;
    let provider = world.provider();
    world.volume("ann").await;
    world.status(true, "claude.ai");
    world.engine.queue(&world.image, Transcript::new(0).held());
    let run = provider.run(TaskRequest::new("ann", "explain", vec![PASSAGE.to_owned()]));
    let stopped = tokio::time::timeout(Duration::from_millis(500), run).await;
    assert!(stopped.is_err(), "the explain was still running");
    for _ in 0..400 {
        if world.engine.containers() == 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(world.engine.containers(), 0, "the dropped run's container is gone");
}

fn report(from: &str, account: &str, copy: &str, access: &str) -> String {
    let body = json!({"from": from, "credentials": credentials(access), "account": account, "copyAccount": copy});
    format!(
        "wordperch-result 5eedc000nonce {}\n",
        base64::engine::general_purpose::STANDARD.encode(body.to_string())
    )
}

#[tokio::test]
async fn a_refreshed_sign_in_is_written_back_only_by_the_rules() {
    let world = world().await;
    let volume = world.volume("ann").await;
    let containers = ClaudeContainers::new(
        world.runtime.clone(),
        &world.image,
        &world.prepare,
        Arc::clone(&world.hosting.proxy),
        Some(Arc::clone(&world.runs)),
    )
    .unwrap()
    .fixed_nonce("5eedc000nonce");
    let program = Program {
        containers,
        version: VERSION.into(),
        sha256: program_sha(),
        volume,
        runs: Some(Arc::clone(&world.runs)),
    };
    let from = "ab".repeat(32);
    let access = secret("access");
    let status = json!({"loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty"}).to_string();
    let scripted = |stderr: &str| Transcript::new(0).stdout(&status).stderr("warming up\n").stderr(stderr);
    for (stored, outcome) in [(0, "completed"), (3, "discarded"), (1, "failed")] {
        world
            .engine
            .queue(&world.image, scripted(&report(&from, "acct", "acct", &access)));
        world.engine.queue(&world.image, Transcript::new(stored).input());
        assert_eq!(claude::status(&program, &quick()).await, Ok(ClaudeAccount::Plan));
        assert_eq!(world.ledger()[0].0, "credentials");
        assert_eq!(world.ledger()[0].1, outcome);
    }
    let store = world.engine.inputs().last().cloned().unwrap();
    assert_eq!(store.command, ["store", from.as_str()]);
    assert_eq!(
        store.bytes,
        credentials(&access).into_bytes(),
        "the sign-in goes only to standard input"
    );
    world
        .engine
        .queue(&world.image, scripted(&report(&from, "acct", "other", &access)));
    assert_eq!(claude::status(&program, &quick()).await, Ok(ClaudeAccount::Plan));
    assert_eq!(
        world.ledger()[0],
        (
            "credentials".to_owned(),
            "refused".to_owned(),
            Some("The refreshed sign-in belongs to another account".to_owned())
        )
    );
    let stores = world
        .claude_runs()
        .into_iter()
        .filter(|c| c["Cmd"][0] == "store")
        .count();
    assert_eq!(stores, 3, "a refused report never reaches the volume");
    assert!(!world.created().contains(&access));
    assert!(!format!("{:?}", world.ledger()).contains(&access));
}

#[tokio::test]
async fn sign_out_removes_the_volume_only_when_claude_confirms() {
    let world = world().await;
    let provider = world.provider();
    assert_eq!(provider.disconnect("ann").await, Ok(Disconnection::Removed));
    world.volume("ann").await;
    world.engine.queue(&world.image, Transcript::new(0));
    world.status(true, "claude.ai");
    assert_eq!(provider.disconnect("ann").await, Ok(Disconnection::Unconfirmed));
    assert_eq!(
        world.engine.volumes().len(),
        1,
        "an unconfirmed sign-out keeps the volume"
    );
    world.engine.queue(&world.image, Transcript::new(0));
    world.status(false, "none");
    assert_eq!(provider.disconnect("ann").await, Ok(Disconnection::Removed));
    assert_eq!(world.engine.volumes(), Vec::<String>::new());
    let logout = world
        .claude_runs()
        .into_iter()
        .find(|c| c["Cmd"] == json!(["auth", "logout"]))
        .unwrap();
    assert_eq!(logout["Entrypoint"], json!([claude::BINARY]));
}

#[tokio::test]
async fn without_an_engine_every_step_is_refused_and_recorded() {
    let world = world().await;
    let mut hosting = world.hosting.clone();
    hosting.runtime = None;
    let provider = ClaudeProvider::new(hosting, quick());
    let refused = provider.status("ann").await.unwrap_err();
    assert_eq!(refused.problem, Problem::Unavailable);
    assert_eq!(refused.detail.as_deref(), Some(wordperch_agents::host::NO_ENGINE));
    assert_eq!(
        provider.begin_sign_in("ann").await.err().unwrap().problem,
        Problem::Unavailable
    );
    let ledger = world.ledger();
    assert_eq!(ledger[0].0, "other");
    assert_eq!(
        ledger[1],
        (
            "status".into(),
            "refused".into(),
            Some(wordperch_agents::host::NO_ENGINE.into())
        )
    );
    let readers = ReaderProviders::new(Arc::new(provider), Identity::Claude);
    assert_eq!(
        readers.status("ann").await.unwrap_err().to_string(),
        "claude_unavailable"
    );
}

fn file(dir: &std::path::Path, name: &str, bytes: &[u8], mode: u32) -> std::path::PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
    path
}

/// A tiny 64-bit little-endian ELF whose only program header names `loader` as its interpreter.
fn elf(loader: &str) -> Vec<u8> {
    let mut bytes = vec![0u8; 0x100];
    bytes[..6].copy_from_slice(&[0x7f, b'E', b'L', b'F', 2, 1]);
    bytes[0x20..0x28].copy_from_slice(&0x40u64.to_le_bytes());
    bytes[0x36..0x38].copy_from_slice(&0x38u16.to_le_bytes());
    bytes[0x38..0x3a].copy_from_slice(&1u16.to_le_bytes());
    bytes[0x40..0x44].copy_from_slice(&3u32.to_le_bytes());
    bytes[0x48..0x50].copy_from_slice(&0x80u64.to_le_bytes());
    bytes[0x60..0x68].copy_from_slice(&(loader.len() as u64 + 1).to_le_bytes());
    bytes[0x80..0x80 + loader.len()].copy_from_slice(loader.as_bytes());
    bytes
}

#[test]
fn only_anthropics_unmodified_program_is_accepted() {
    let dir = tempfile::tempdir().unwrap();
    let program = elf("/lib64/ld-linux-x86-64.so.2");
    let path = file(dir.path(), "claude", &program, 0o755);
    let published = BTreeMap::from([(VERSION.to_owned(), hex(&sha2::Sha256::digest(&program)))]);
    let install = claude::verify(&path, &published).unwrap();
    assert_eq!(install.version, VERSION);
    assert_eq!(format!("{install:?}"), "ClaudeInstall(2.1.337)");
    let refusal = |name: &str, bytes: &[u8], mode: u32| {
        claude::verify(&file(dir.path(), name, bytes, mode), &published).unwrap_err()
    };
    assert_eq!(refusal("wrapper", b"#!/bin/sh\nexec claude", 0o755), Wrapper);
    assert_eq!(
        refusal("patched", &elf("/nix/store/x-glibc/lib/ld-linux-x86-64.so.2"), 0o755),
        Patched
    );
    assert_eq!(
        refusal("other", &elf("/lib64/ld-linux-x86-64.so.2")[..0xff], 0o755),
        Unknown
    );
    assert_eq!(refusal("shared", &program, 0o777), SharedWrite);
    assert_eq!(refusal("plain", &program, 0o644), NotAFile);
    assert_eq!(
        claude::verify(&dir.path().join("none"), &published).unwrap_err(),
        Missing
    );
    assert_eq!(
        claude::interpreter(&path).as_deref(),
        Some("/lib64/ld-linux-x86-64.so.2")
    );
}

#[tokio::test]
async fn the_image_plan_waits_refuses_and_qualifies() {
    let world = world().await;
    let dir = tempfile::tempdir().unwrap();
    let program = elf("/lib64/ld-linux-x86-64.so.2");
    let path = file(dir.path(), "claude", &program, 0o755);
    let sha = hex(&sha2::Sha256::digest(&program));
    let published = BTreeMap::from([(VERSION.to_owned(), sha.clone())]);
    let glibc = dir.path().join("glibc");
    std::fs::create_dir(&glibc).unwrap();
    for name in ["ld-linux-x86-64.so.2"].iter().chain(claude::LIBRARIES.iter()) {
        file(&glibc, name, b"synthetic library", 0o755);
    }
    let trust = file(dir.path(), "ca.pem", b"synthetic trust store", 0o644);
    let hosting = wordperch_agents::host::Hosting {
        prepare: Arc::clone(&world.hosting.prepare),
        proxy: Arc::clone(&world.hosting.proxy),
    };
    let launcher: claude::LauncherFn = Arc::new(|| Ok(b"synthetic launcher".to_vec()));
    let env = |pairs: Vec<(&'static str, String)>| -> wordperch_agents::host::Env {
        Arc::new(move |name| pairs.iter().find(|(k, _)| *k == name).map(|(_, v)| v.clone()))
    };
    let plan = |e: &wordperch_agents::host::Env| {
        claude::plan_with(&world.runtime, e, &hosting, &published, Arc::clone(&launcher)).unwrap()
    };
    let waits = |p: &wordperch_agents::updates::HarnessPlan| match &p.source {
        ProgramSource::Refused(reason) => reason.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(waits(&plan(&env(vec![]))), wordperch_agents::host::VENDOR_WAITING);
    let chosen = path.display().to_string();
    assert_eq!(
        waits(&plan(&env(vec![("WORDPERCH_CLAUDE_PROGRAM", chosen.clone())]))),
        "Set WORDPERCH_CLAUDE_GLIBC to the folder holding the C library Claude needs"
    );
    let wrapper = file(dir.path(), "wrapper", b"#!/bin/sh\n", 0o755).display().to_string();
    let glibc_set = ("WORDPERCH_CLAUDE_GLIBC", glibc.display().to_string());
    let refused = plan(&env(vec![("WORDPERCH_CLAUDE_PROGRAM", wrapper), glibc_set.clone()]));
    assert!(waits(&refused).starts_with("The chosen Claude program is refused: That is a launcher script"));
    let trust_set = ("WORDPERCH_CLAUDE_TRUST_STORE", trust.display().to_string());
    let ready = plan(&env(vec![("WORDPERCH_CLAUDE_PROGRAM", chosen), glibc_set, trust_set]));
    assert!(ready.unmanaged);
    assert_eq!(ready.recipe.version, VERSION);
    let layout = (ready.layout)(&program).unwrap();
    assert_eq!(layout.labels[claude::LABEL], sha);
    assert_eq!(
        layout.labels[claude::LAUNCH_LABEL],
        hex(&sha2::Sha256::digest(b"synthetic launcher"))
    );
    assert_eq!(layout.entrypoint, [claude::BINARY]);
    assert!(layout.files.iter().any(|f| f.path == "opt/claude/launch"));
    world.engine.image(
        "wp/claude:candidate",
        json!({claude::LABEL: sha, claude::LAUNCH_LABEL: "1a".repeat(32)}),
    );
    let candidate = id("wp/claude:candidate");
    let signed_out = json!({"loggedIn": false}).to_string();
    world
        .engine
        .queue(&candidate, Transcript::new(0).stdout("2.1.337 (Claude Code)\n"));
    world.engine.queue(&candidate, Transcript::new(0).stdout(&signed_out));
    assert_eq!((ready.smoke)(candidate.clone()).await, Vec::<String>::new());
    let signed_in = json!({"loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty"}).to_string();
    world
        .engine
        .queue(&candidate, Transcript::new(0).stdout("2.0.1 (Claude Code)\n"));
    world.engine.queue(&candidate, Transcript::new(0).stdout(&signed_in));
    assert_eq!(
        (ready.smoke)(candidate).await,
        [
            "Claude reported another version",
            "Claude did not report signed out in an empty volume"
        ]
    );
    assert!(world.engine.volumes().is_empty(), "the scratch volumes are removed");
}

#[tokio::test]
async fn a_study_explain_runs_through_the_gate_on_the_explain_only_route() {
    use wordperch_intelligence::gate::{self, Gated};
    use wordperch_intelligence::providers::routes;
    use wordperch_intelligence::providers::task::StudyItem;
    use wordperch_intelligence::tasks::model::Status;
    use wordperch_intelligence::tasks::store::Tasks;

    let world = world().await;
    world.volume("ann").await;
    world.status(true, "claude.ai");
    world.engine.queue(
        &world.image,
        Transcript::new(0)
            .input()
            .stdout(&events("claude-haiku-4-5", &grounded())),
    );
    let (_dir, store) = support::store::store();
    let tasks = Tasks::new(store.clone());
    let readers = ReaderProviders::new(Arc::new(world.provider()), Identity::Claude);
    let route = routes::claude(support::store::entry("claude", readers));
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
    assert_eq!(
        result.draft,
        Draft::StudySet(vec![StudyItem {
            passage: 0,
            kind: "Meaning".into(),
            point: "Elinor goes to the harbour early, as the letter told her to.".into(),
            prompt: String::new(),
            quote: "walked to the harbour at dawn".into(),
        }])
    );
    assert_eq!(support::store::receipt(&store).as_deref(), Some("completed"));
    let task = tasks.get("ann", support::store::OP).unwrap().unwrap();
    assert_eq!(task.status, Status::Done);
    let provider = task.provider.unwrap();
    assert_eq!(
        (
            provider.label.as_str(),
            provider.monogram.as_str(),
            provider.account.as_deref(),
            provider.model.as_deref()
        ),
        ("Claude", "CL", Some("your plan"), Some("haiku"))
    );
    let explain = world.engine.inputs().last().cloned().unwrap();
    assert_eq!(
        explain.bytes,
        PASSAGE.as_bytes(),
        "the one passage goes only to standard input"
    );
}
