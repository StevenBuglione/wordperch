use serde_json::{Value, json};
use wordperch_harness::bench::Bench;
use wordperch_harness::contract::{Said, StandIn};
use wordperch_harness::{Input, Operation, Output, Piece, Problem, Task};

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
        program_version: "0.180.0".into(),
        tools: wordperch_harness::contract::tools(),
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
fn a_finished_summary_is_passed_on_once_and_nothing_after_a_stop() {
    let summary =
        |kind: &str, text: &str| json!({"type": kind, "item": {"id": "i0", "type": "reasoning", "text": text}});
    let mut bench = asked();
    bench.line(&summary("item.started", ""));
    bench.line(&summary("item.updated", "**Reading"));
    bench.line(&summary("item.completed", "**Reading the passage**"));
    bench.line(&summary("item.completed", " "));
    let told: Vec<Output> = bench.outputs.iter().skip(1).cloned().collect();
    let thought = Piece {
        text: "**Reading the passage**".into(),
        last: true,
    };
    assert_eq!(told, [Output::Reasoning(thought)]);
    bench.handle(Input::Stop);
    let before = bench.outputs.len();
    bench.line(&summary("item.completed", "Going on"));
    assert_eq!(bench.outputs.len(), before);
    bench.handle(Input::Exited(None));
    assert_eq!(bench.ending().unwrap().unwrap_err().problem, Problem::Cancelled);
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

struct Program {
    tool: Option<String>,
    task: bool,
}

impl StandIn for Program {
    fn start(arguments: &[String]) -> (Self, Said) {
        let task = arguments.first().is_some_and(|first| first == "exec");
        (Self { tool: None, task }, Said::default())
    }

    fn read(&mut self, line: &str) -> Said {
        let asked: Value = serde_json::from_str(line).unwrap_or_default();
        match asked["method"].as_str() {
            Some("initialize") => Said::default().line(json!({"id": asked["id"], "result": {}}).to_string()),
            Some("account/read") => {
                let plan = json!({"account": {"type": "chatgpt", "email": "reader@example.org", "planType": "plus"}});
                Said::default().line(json!({"id": asked["id"], "result": plan}).to_string())
            }
            _ => Said::default(),
        }
    }

    fn uses(&mut self, tool: &str) {
        self.tool = Some(tool.to_owned());
    }

    fn input_closed(&mut self) -> Said {
        if !self.task {
            return Said::default();
        }
        let mut events = events("{\"meaning\":\"She goes early.\"}");
        if let Some(tool) = &self.tool {
            for kind in ["item.started", "item.completed"] {
                events.insert(
                    3,
                    json!({"type": kind, "item":
                    {"id": "i5", "type": "mcp_tool_call", "server": "wordperch", "tool": tool}}),
                );
            }
        }
        events
            .iter()
            .map(ToString::to_string)
            .fold(Said::default(), Said::line)
            .exit(0)
    }
}

wordperch_harness::agent_harness_contract!(Codex, Program, include_str!("../../plugin.json"));
