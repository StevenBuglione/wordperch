#![expect(clippy::unwrap_used, reason = "tests stop at the first failure")]

use std::path::PathBuf;

use serde_json::{Value, json};
use wordperch_harness_api::{Harness as _, Input, Operation, Outcome, Output, Problem, Task, Tools};
use wordperch_plugins::harness::{Bounds, Translator};

const BOOK_TOOLS: [&str; 5] = ["search_book", "recap", "read_chat", "list_chapters", "get_chapter"];

fn read(path: &str) -> Vec<u8> {
    std::fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap()
}

fn recorded(name: &str) -> Vec<Value> {
    let text = String::from_utf8(read(&format!("tests/live/{name}.jsonl"))).unwrap();
    text.lines().map(|line| serde_json::from_str(line).unwrap()).collect()
}

fn question(program_version: &str) -> Operation {
    Operation::Task(Task {
        name: "ask".into(),
        prompt: "Who has the compass?".into(),
        model: Some("sonnet".into()),
        program_version: program_version.into(),
        tools: Tools {
            server: "wordperch".into(),
            url: "http://127.0.0.1:1/mcp".into(),
            token: "made-up".into(),
            names: BOOK_TOOLS.map(str::to_owned).to_vec(),
        },
        ..Task::default()
    })
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Replayed {
    accepted: usize,
    tools: Vec<String>,
    ended: Option<Outcome>,
}

async fn replay(program: &str, version: &str, frames: &[Value]) -> Replayed {
    let package = read(&format!("../../plugins/harnesses/{program}/wordperch-{program}.wasm"));
    let translator = Translator::new(&package, Bounds::default()).unwrap();
    let (mut session, _) = translator.open(question(version)).await.unwrap();
    let mut replayed = Replayed::default();
    let lines = frames.iter().map(|frame| Input::Line(frame.to_string()));
    for input in lines.chain([Input::Exited(Some(0))]) {
        let accepted = matches!(input, Input::Line(_));
        for output in session.handle(input).await.unwrap() {
            if let Output::UsedTool(name) = output {
                replayed.tools.push(name);
            } else if let Output::Ended(outcome) = output {
                replayed.ended = Some(outcome);
            }
        }
        if replayed.ended.is_some() {
            break;
        }
        replayed.accepted += usize::from(accepted);
    }
    replayed
}

fn failed(replayed: &Replayed) -> (Problem, &str) {
    let failure = replayed.ended.as_ref().and_then(|ended| match ended {
        Outcome::Failed(failure) => Some(failure),
        Outcome::Finished(_) => None,
    });
    let failure = failure.unwrap();
    (failure.problem, failure.detail.as_deref().unwrap_or_default())
}

fn claudes_documented_ending() -> [Value; 3] {
    let session = "s-made-up";
    let call = json!({"type": "tool_use", "id": "t3", "name": "StructuredOutput", "input": {"answer": "Teo."}});
    let taken = json!({"type": "tool_result", "tool_use_id": "t3", "content": "made up"});
    [
        json!({"type": "assistant", "session_id": session, "parent_tool_use_id": null,
            "message": {"model": "claude-sonnet-5-5", "role": "assistant", "content": [call]}}),
        json!({"type": "user", "session_id": session, "parent_tool_use_id": null,
            "message": {"role": "user", "content": [taken]}}),
        json!({"type": "result", "subtype": "success", "session_id": session, "is_error": false,
            "permission_denials": [], "structured_output": {"answer": "Teo."}}),
    ]
}

#[tokio::test]
async fn every_line_of_claudes_live_chat_is_accepted_and_its_documented_ending_completes_it() {
    let mut frames = recorded("claude-2.1.337");
    let cut_short = replay("claude", "2.1.337", &frames).await;
    assert_eq!((cut_short.accepted, frames.len()), (108, 108));
    assert_eq!(cut_short.tools, ["search_book", "recap"]);
    assert_eq!(failed(&cut_short), (Problem::Failed, "did not finish its answer"));

    frames.extend(claudes_documented_ending());
    let whole = replay("claude", "2.1.337", &frames).await;
    assert_eq!(
        whole.ended,
        Some(Outcome::Finished(json!({"answer": "Teo."}).to_string()))
    );
}

#[tokio::test]
async fn chatgpts_live_chat_completes_with_its_last_message() {
    let frames = recorded("codex-0.180.0");
    let whole = replay("codex", "0.180.0", &frames).await;
    assert_eq!((whole.accepted, frames.len()), (21, 21));
    assert_eq!(whole.tools.len(), 5);
    assert_eq!(whole.ended, Some(Outcome::Finished("Teo has it first.".into())));
}

#[tokio::test]
async fn chatgpts_first_live_chat_is_accepted_up_to_where_it_was_cut_off() {
    let frames = recorded("codex-0.180.0-first");
    let cut_short = replay("codex", "0.180.0", &frames).await;
    assert_eq!((cut_short.accepted, frames.len()), (17, 17));
    assert_eq!(failed(&cut_short), (Problem::Failed, "did not finish its answer"));
}
