use serde_json::{Value, json};
use wordperch_harness::bench::Bench;
use wordperch_harness::{Input, Operation, Output, Problem, Task};

use crate::Codex;
use crate::tests::spec;

const PROMPT: &str = "Explain.\n\nExcerpt:\nElinor walked to the harbour at dawn.";

fn asked() -> Bench<Codex> {
    let task = Task {
        name: "explain".into(),
        instructions: String::new(),
        prompt: PROMPT.into(),
        images: Vec::new(),
        schema: None,
        model: None,
        program_version: "0.177.4".into(),
        tools: Vec::new(),
    };
    let bench = Bench::open(&spec(), Operation::Task(task));
    assert_eq!(bench.written.len(), PROMPT.lines().count());
    assert_eq!(bench.outputs, [Output::CloseInput]);
    bench
}

fn events(answer: &str) -> Vec<Value> {
    vec![
        json!({"type": "thread.started", "thread_id": "th_5eedc000-1"}),
        json!({"type": "turn.started"}),
        json!({"type": "item.completed", "item": {"id": "i0", "type": "reasoning", "text": "Reading"}}),
        json!({"type": "item.completed", "item": {"id": "i1", "type": "agent_message", "text": answer}}),
        json!({"type": "turn.completed", "usage": {"input_tokens": 120, "output_tokens": 30}}),
    ]
}

fn problem(line: &Value) -> Problem {
    let mut bench = asked();
    bench.line(line);
    bench.ending().unwrap().unwrap_err().problem
}

#[test]
fn one_answer_ends_whole_with_its_reference_and_usage() {
    let mut bench = asked();
    for event in events("She goes early.") {
        bench.line(&event);
    }
    assert!(bench.is_open(), "the answer waits for the program to end");
    bench.handle(Input::Exited(Some(0)));
    assert_eq!(bench.ending().unwrap(), Ok("She goes early."));
    assert!(bench.outputs.contains(&Output::Reference("th_5eedc000-1".into())));
    let counted = bench.outputs.iter().any(|output| {
        matches!(output, Output::Usage(usage) if (usage.input_units, usage.output_units) == (Some(120), Some(30)))
    });
    assert!(counted);
}

#[test]
fn tools_refusals_and_unknown_events_stop_it() {
    let tool = json!({"type": "item.started", "item": {"type": "command_execution", "command": "ls"}});
    assert_eq!(problem(&tool), Problem::NotAllowed);
    let refused = json!({"type": "turn.failed", "error": {"message": "401 Unauthorized: refresh token expired"}});
    assert_eq!(problem(&refused), Problem::SignedOut);
    assert_eq!(problem(&json!("not an event")), Problem::Failed);
    assert_eq!(problem(&json!({"type": "session.created"})), Problem::Failed);
}

#[test]
fn an_unfinished_turn_is_a_failure() {
    let mut bench = asked();
    for event in events("She goes early.").iter().take(4) {
        bench.line(event);
    }
    bench.handle(Input::Exited(Some(0)));
    assert_eq!(bench.ending().unwrap().unwrap_err().problem, Problem::Failed);
}

fn left_with(events: &[Value]) -> Problem {
    let mut bench = asked();
    for event in events {
        bench.line(event);
    }
    assert!(bench.is_open(), "a report alone doesn't end the turn");
    bench.handle(Input::Exited(Some(1)));
    bench.ending().unwrap().unwrap_err().problem
}

#[test]
fn a_warning_doesnt_cost_the_reader_the_answer() {
    let warning = "Code Mode is unavailable because failed to spawn code-mode host \
        /opt/codex/codex-code-mode-host: host executable was not found. Code mode will fail closed.";
    let mut bench = asked();
    let mut events = events("She goes early.");
    events.insert(
        1,
        json!({"type": "item.completed", "item": {"id": "i9", "type": "error", "message": warning}}),
    );
    events.insert(3, json!({"type": "error", "message": "Reconnecting... 1/5"}));
    for event in events {
        bench.line(&event);
    }
    bench.handle(Input::Exited(Some(0)));
    assert_eq!(bench.ending().unwrap(), Ok("She goes early."));
}

#[test]
fn a_report_explains_a_turn_that_never_answered() {
    let warning = json!({"type": "item.completed", "item": {"type": "error", "message": "Code Mode is unavailable"}});
    let limit = json!({"type": "error", "message": "You've hit your usage limit"});
    assert_eq!(left_with(std::slice::from_ref(&warning)), Problem::Failed);
    assert_eq!(left_with(&[warning.clone(), limit.clone()]), Problem::Account);
    assert_eq!(left_with(&[limit, warning]), Problem::Account);
}
