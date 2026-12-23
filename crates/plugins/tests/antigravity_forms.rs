#![expect(clippy::unwrap_used, reason = "tests stop at the first failure")]

use std::path::PathBuf;

use serde_json::{Value, json};
use wasmtime::component::Component;
use wordperch_harness_api::{Harness as _, Input, Operation, Outcome, Output, Problem, Task, Tools};
use wordperch_plugins::harness::{Bounds, Translator};

fn read(path: &str) -> Vec<u8> {
    std::fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap()
}

fn recorded(name: &str) -> Vec<Value> {
    let text = String::from_utf8(read(&format!("tests/live/antigravity-{name}.jsonl"))).unwrap();
    text.lines().map(|line| serde_json::from_str(line).unwrap()).collect()
}

fn question() -> Operation {
    Operation::Task(Task {
        name: "ask".into(),
        prompt: "Who has the compass?".into(),
        program_version: "1.5.29".into(),
        tools: Tools {
            server: "wordperch".into(),
            url: "http://127.0.0.1:1/mcp".into(),
            token: "made-up".into(),
            names: vec!["search_book".into(), "recap".into()],
        },
        ..Task::default()
    })
}

#[derive(Debug, Default)]
struct Replayed {
    tools: Vec<String>,
    chosen: Vec<Value>,
    ended: Option<Outcome>,
}

async fn replay(frames: &[Value]) -> Replayed {
    let package = read("../../plugins/harnesses/antigravity/wordperch-antigravity.wasm");
    let engine = wordperch_plugins::engine::ticking().unwrap();
    let component = Component::new(&engine, package).unwrap();
    let translator = Translator::of(engine, &component, Bounds::default()).unwrap();
    let (mut session, _) = translator.open(question()).await.unwrap();
    let mut replayed = Replayed::default();
    let lines = frames.iter().map(|frame| Input::Line(frame.to_string()));
    for input in lines.chain([Input::Exited(Some(0))]) {
        for output in session.handle(input).await.unwrap() {
            if let Output::UsedTool(name) = output {
                replayed.tools.push(name);
            } else if let Output::Write(line) = output {
                let sent: Value = serde_json::from_str(&line).unwrap();
                replayed
                    .chosen
                    .extend(sent.pointer("/result/outcome/optionId").cloned());
            } else if let Output::Ended(outcome) = output {
                replayed.ended = Some(outcome);
                return replayed;
            }
        }
    }
    replayed
}

fn answered() -> Outcome {
    Outcome::Finished("Teo has it.".into())
}

#[tokio::test]
async fn a_tool_loaded_up_front_is_allowed_and_the_answer_arrives() {
    let replayed = replay(&recorded("eager")).await;
    assert_eq!(replayed.ended, Some(answered()));
    assert_eq!(replayed.tools, ["search_book"]);
    assert_eq!(replayed.chosen, [json!("allow")]);
}

#[tokio::test]
async fn a_tool_reached_on_demand_is_allowed_and_the_answer_arrives() {
    let replayed = replay(&recorded("on-demand")).await;
    assert_eq!(replayed.ended, Some(answered()));
    assert_eq!(replayed.tools, ["search_book"]);
    assert_eq!(replayed.chosen, [json!("allow")]);
}

#[tokio::test]
async fn a_denied_command_titled_like_our_tool_leaves_the_answer_running() {
    let replayed = replay(&recorded("denied")).await;
    assert_eq!(replayed.ended, Some(answered()));
    assert_eq!(replayed.tools, Vec::<String>::new());
    assert_eq!(replayed.chosen, [json!("deny")]);
}

#[tokio::test]
async fn the_same_command_once_completed_ends_the_answer() {
    let mut frames = recorded("denied");
    for frame in &mut frames {
        if let Some(status) = frame
            .pointer_mut("/params/update/status")
            .filter(|status| **status == "failed")
        {
            *status = json!("completed");
        }
    }
    let Some(Outcome::Failed(failure)) = replay(&frames).await.ended else {
        panic!("the answer went on")
    };
    assert_eq!(failure.problem, Problem::NotAllowed);
    assert_eq!(
        failure.detail.as_deref(),
        Some("used a tool that isn't WordPerch's: run_command")
    );
}
