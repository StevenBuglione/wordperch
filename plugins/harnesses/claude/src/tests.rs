use serde_json::{Value, json};
use wordperch_harness::bench::Bench;
use wordperch_harness::contract::{Said, StandIn};
use wordperch_harness::{AccountState, HarnessSpec, Input, Operation, Output, Problem, Task, ToolServer, Values};

use crate::Claude;

const VERSION: &str = "2.1.337";
const SESSION: &str = "s-5eedc000";

fn spec() -> HarnessSpec {
    let manifest: Value = serde_json::from_str(include_str!("../plugin.json")).unwrap();
    let spec: HarnessSpec = serde_json::from_value(manifest["harness"].clone()).unwrap();
    assert_eq!(spec.problems(), Vec::<String>::new());
    spec
}

fn asked(version: &str) -> Bench<Claude> {
    let task = Task {
        name: "explain".into(),
        instructions: "Explain it.".into(),
        prompt: "Elinor walked to the harbour at dawn.".into(),
        images: Vec::new(),
        schema: Some("{}".into()),
        model: Some("haiku".into()),
        program_version: version.into(),
        tools: wordperch_harness::contract::tools(),
    };
    let bench = Bench::open(&spec(), Operation::Task(task));
    assert_eq!(bench.written, [json!("Elinor walked to the harbour at dawn.")]);
    assert_eq!(bench.outputs, [Output::CloseInput]);
    bench
}

fn output() -> Value {
    json!({"meaning": "She goes early.", "evidence": "at dawn"})
}

fn said(content: &Value) -> Value {
    json!({"type": "assistant", "session_id": SESSION, "message": {"model": "claude-haiku-4-5", "content": [content]}})
}

fn events() -> Vec<Value> {
    vec![
        json!({"type": "system", "subtype": "status"}),
        json!({"type": "system", "subtype": "init", "session_id": SESSION, "model": "claude-haiku-4-5",
            "claude_code_version": VERSION, "tools": ["StructuredOutput", "mcp__wordperch__search_book"], "slash_commands": [], "skills": [],
            "mcp_servers": [{"name": "wordperch", "status": "connected"}], "apiKeySource": "none", "permissionMode": "dontAsk", "cwd": "/work",
            "plugins": [{"name": "core", "path": "builtin"}]}),
        said(&json!({"type": "tool_use", "id": "t1", "name": "StructuredOutput", "input": output()})),
        json!({"type": "user", "session_id": SESSION, "message": {"content": [{"type": "tool_result", "tool_use_id": "t1"}]}}),
        json!({"type": "rate_limit_event", "session_id": SESSION}),
        json!({"type": "result", "session_id": SESSION, "subtype": "success", "is_error": false,
            "permission_denials": [], "structured_output": output()}),
    ]
}

fn played(version: &str, events: &[Value]) -> Result<String, Problem> {
    let mut bench = asked(version);
    for event in events {
        bench.line(event);
    }
    bench.handle(Input::Exited(Some(0)));
    let ending = bench.ending().unwrap();
    ending.map(str::to_owned).map_err(|failure| failure.problem)
}

fn with(index: usize, event: Value) -> Result<String, Problem> {
    let mut changed = events();
    *changed.get_mut(index).unwrap() = event;
    played(VERSION, &changed)
}

#[test]
fn the_event_stream_gives_one_answer() {
    assert_eq!(played(VERSION, &events()), Ok(output().to_string()));
    let mut twice = events();
    twice.push(json!({"type": "result"}));
    assert_eq!(played(VERSION, &twice), Err(Problem::Failed));
    assert_eq!(played(VERSION, &[]), Err(Problem::Failed));
    assert_eq!(played(VERSION, &[json!("not an event")]), Err(Problem::Failed));
    let failed =
        json!({"type": "result", "session_id": SESSION, "subtype": "error_during_execution", "is_error": true});
    assert_eq!(with(5, failed), Err(Problem::Failed));
}

#[test]
fn anything_beyond_the_answer_stops_it() {
    let started = events().get(1).cloned().unwrap();
    for (name, value) in [
        ("tools", json!(["StructuredOutput", "Bash"])),
        ("skills", json!(["pdf"])),
        ("mcp_servers", json!([{"name": "files", "status": "connected"}])),
        ("mcp_servers", json!([{"name": "wordperch", "status": "failed"}])),
        ("mcp_servers", json!([])),
        ("cwd", json!("/profile")),
        ("apiKeySource", json!("user")),
        ("permissionMode", json!("bypassPermissions")),
        ("additional_directories", json!(["/profile"])),
        ("plugins", json!([{"name": "other", "path": "/profile/plugin"}])),
    ] {
        let mut changed = started.clone();
        changed[name] = value;
        assert_eq!(with(1, changed), Err(Problem::NotAllowed), "{name}");
    }
    assert_eq!(played("2.0.0", &events()), Err(Problem::NotAllowed), "another version");
    let bash = json!({"type": "tool_use", "id": "t2", "name": "Bash"});
    assert_eq!(with(2, said(&bash)), Err(Problem::NotAllowed));
    let hook = json!({"type": "system", "subtype": "hook_started"});
    assert_eq!(with(0, hook), Err(Problem::NotAllowed));
    let result = events().pop().unwrap();
    assert_eq!(
        played(VERSION, &[result]),
        Err(Problem::NotAllowed),
        "before it started"
    );
}

#[test]
fn another_model_and_a_lost_sign_in_are_told_apart() {
    let mut other = events().get(1).cloned().unwrap();
    other["model"] = json!("claude-sonnet-4-5");
    assert_eq!(with(1, other), Err(Problem::Failed));
    let synthetic = json!({"type": "assistant", "session_id": SESSION, "message": {"model": "<synthetic>"}});
    assert_eq!(with(2, synthetic.clone()), Err(Problem::SignedOut));
    for (error, problem) in [
        ("authentication_failed", Problem::SignedOut),
        ("billing_error", Problem::Account),
        ("rate_limit", Problem::Quota),
        ("overloaded", Problem::Failed),
        ("something_new", Problem::Failed),
    ] {
        let mut refused = synthetic.clone();
        refused["error"] = json!(error);
        assert_eq!(with(2, refused), Err(problem), "{error}");
    }
}

#[test]
fn only_a_claude_plan_counts_as_connected() {
    for (status, state) in [
        (
            json!({"loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty"}),
            AccountState::Connected,
        ),
        (
            json!({"loggedIn": true, "authMethod": "console", "apiProvider": "firstParty"}),
            AccountState::OtherAccount,
        ),
        (json!({"loggedIn": false}), AccountState::SignedOut),
    ] {
        let mut bench = Bench::<Claude>::open(&spec(), Operation::Account);
        for line in serde_json::to_string_pretty(&status).unwrap().lines() {
            bench.handle(Input::Line(line.to_owned()));
        }
        bench.handle(Input::Exited(Some(0)));
        assert!(bench.outputs.contains(&Output::Account(state)), "{status}");
        assert_eq!(bench.ending().unwrap(), Ok(""));
    }
    let mut silent = Bench::<Claude>::open(&spec(), Operation::Account);
    silent.handle(Input::Exited(Some(1)));
    assert_eq!(silent.ending().unwrap().unwrap_err().problem, Problem::Account);
}

#[test]
fn the_command_line_offers_only_wordperchs_tools() {
    let values = Values {
        model: Some("sonnet"),
        instructions: Some("Explain it."),
        schema: Some("{}"),
        voice: None,
        tools: Some(ToolServer {
            url: "http://10.88.0.2:8090/mcp",
            token: "wpt_one",
        }),
    };
    let arguments = spec().task.unwrap().arguments(values).unwrap();
    assert_eq!(arguments.first().map(String::as_str), Some("--print"));
    for pair in [
        ["--model", "sonnet"],
        ["--tools", ""],
        ["--system-prompt", "Explain it."],
        ["--json-schema", "{}"],
        ["--allowedTools", "mcp__wordperch"],
    ] {
        assert!(arguments.windows(2).any(|found| found == pair), "{pair:?}");
    }
    let config = arguments
        .iter()
        .skip_while(|one| *one != "--mcp-config")
        .nth(1)
        .unwrap();
    let config: Value = serde_json::from_str(config).unwrap();
    let server = &config["mcpServers"]["wordperch"];
    assert_eq!(server["url"], "http://10.88.0.2:8090/mcp");
    assert_eq!(server["headers"]["Authorization"], "Bearer wpt_one");
}

#[derive(Default)]
struct Program {
    tool: Option<String>,
    account: bool,
}

impl StandIn for Program {
    fn start(arguments: &[String]) -> (Self, Said) {
        let account = arguments.first().is_some_and(|first| first == "auth");
        let status = json!({"loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty"});
        let said = if account {
            Said::default().line(status.to_string()).exit(0)
        } else {
            Said::default()
        };
        (Self { tool: None, account }, said)
    }

    fn read(&mut self, _: &str) -> Said {
        Said::default()
    }

    fn uses(&mut self, tool: &str) {
        self.tool = Some(tool.to_owned());
    }

    fn input_closed(&mut self) -> Said {
        if self.account {
            return Said::default();
        }
        let mut events = events();
        events[1]["claude_code_version"] = json!("1.0.0");
        events.splice(2..2, thinking());
        if let Some(tool) = &self.tool {
            let name = if tool == "search_book" {
                format!("mcp__wordperch__{tool}")
            } else {
                tool.clone()
            };
            events.insert(
                2,
                said(&json!({"type": "tool_use", "id": "w1", "name": name, "input": {}})),
            );
            events.insert(
                3,
                json!({"type": "user", "session_id": SESSION,
                "message": {"content": [{"type": "tool_result", "tool_use_id": "w1"}]}}),
            );
        }
        events
            .iter()
            .map(ToString::to_string)
            .fold(Said::default(), Said::line)
            .exit(0)
    }
}

fn streams(event: &Value) -> Value {
    json!({"type": "stream_event", "session_id": SESSION, "parent_tool_use_id": null, "uuid": "u1", "event": event})
}

fn thinking() -> Vec<Value> {
    let delta = |delta: &Value| streams(&json!({"type": "content_block_delta", "index": 0, "delta": delta}));
    vec![
        streams(&json!({"type": "message_start", "message": {"model": "claude-haiku-4-5"}})),
        streams(
            &json!({"type": "content_block_start", "index": 0, "content_block": {"type": "thinking", "thinking": ""}}),
        ),
        delta(&json!({"type": "thinking_delta", "thinking": "She leaves "})),
        delta(&json!({"type": "thinking_delta", "thinking": "early."})),
        delta(&json!({"type": "signature_delta", "signature": "c2ln"})),
        said(&json!({"type": "thinking", "thinking": "She leaves early.", "signature": "c2ln"})),
        streams(&json!({"type": "content_block_stop", "index": 0})),
        json!({"type": "system", "subtype": "thinking_tokens", "session_id": SESSION, "estimated_tokens": 12}),
        delta(&json!({"type": "input_json_delta", "partial_json": "{\"meaning\""})),
        streams(&json!({"type": "content_block_stop", "index": 1})),
    ]
}

fn thoughts(events: &[Value]) -> Vec<(String, bool)> {
    let mut bench = asked(VERSION);
    for event in events {
        bench.line(event);
    }
    bench.handle(Input::Exited(Some(0)));
    assert_eq!(bench.ending().unwrap(), Ok(output().to_string().as_str()));
    let outputs = bench.outputs.into_iter().filter_map(|output| {
        if let Output::Reasoning(piece) = output {
            Some((piece.text, piece.last))
        } else {
            None
        }
    });
    outputs.collect()
}

#[test]
fn the_summary_of_its_thinking_arrives_in_pieces_and_only_once() {
    let mut played = events();
    played.splice(2..2, thinking());
    let piece = |text: &str, last: bool| (text.to_owned(), last);
    assert_eq!(
        thoughts(&played),
        [piece("She leaves ", false), piece("early.", false), piece("", true)]
    );
    let whole = said(&json!({"type": "thinking", "thinking": "She leaves early.", "signature": "c2ln"}));
    let hidden = said(&json!({"type": "redacted_thinking", "data": "c2VjcmV0"}));
    let omitted = said(&json!({"type": "thinking", "thinking": "", "signature": "c2ln"}));
    let mut played = events();
    played.splice(2..2, [whole, hidden, omitted]);
    assert_eq!(
        thoughts(&played),
        [piece("She leaves early.", true)],
        "a program that sends it whole"
    );
}

wordperch_harness::agent_harness_contract!(Claude, Program, include_str!("../plugin.json"));
