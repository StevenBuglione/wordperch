#![expect(clippy::unwrap_used, reason = "tests stop at the first failure")]

use serde_json::{Value, json};
use wordperch_harness::bench::Bench;
use wordperch_harness::{AccountState, HarnessSpec, Input, Operation, Output, Problem, Task, Values};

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
        tools: Vec::new(),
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
            "claude_code_version": VERSION, "tools": ["StructuredOutput"], "slash_commands": [], "skills": [],
            "mcp_servers": [], "apiKeySource": "none", "permissionMode": "dontAsk", "cwd": "/work",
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
        ("mcp_servers", json!([{"name": "files"}])),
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
    assert_eq!(with(2, synthetic), Err(Problem::SignedOut));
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
fn the_command_line_offers_no_tools() {
    let values = Values {
        model: Some("sonnet"),
        instructions: Some("Explain it."),
        schema: Some("{}"),
    };
    let arguments = spec().task.unwrap().arguments(values).unwrap();
    assert_eq!(arguments.first().map(String::as_str), Some("--print"));
    for pair in [
        ["--model", "sonnet"],
        ["--tools", ""],
        ["--system-prompt", "Explain it."],
        ["--json-schema", "{}"],
    ] {
        assert!(arguments.windows(2).any(|found| found == pair), "{pair:?}");
    }
}
