#![expect(clippy::unwrap_used, reason = "tests fail by panicking")]

mod common;

use std::sync::Arc;

use common::Lab;
use serde_json::{Value, json};
use wordperch_harness_api::{
    Conversation, Harness, Harnesses as _, Input, Loaded, Operation, OperationKind, Outcome, Output, Session, Task,
    Thinking, WorkState,
};
use wordperch_plugins::harness::Installed;

const AGENT: &str = "hello-agent";
const TALK: &str = "hello-talk";

fn package(path: &str) -> Arc<[u8]> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/");
    std::fs::read(format!("{root}{path}")).unwrap().into()
}

fn kept(name: &str) -> Arc<[u8]> {
    package(&format!("tests/earlier/{name}-2.2.wasm"))
}

fn todays(name: &str) -> Arc<[u8]> {
    package(&format!("../../plugins/samples/{name}/{name}.wasm"))
}

async fn agent(lab: &Lab, bytes: Arc<[u8]>) -> Arc<Loaded> {
    lab.host.install(bytes).await.unwrap();
    lab.host.approve(AGENT, &[]).await.unwrap();
    let installed = Installed::new(Some(lab.host.clone()));
    let program = installed.supplied().pop().unwrap().id.clone();
    installed.find(&program).await.unwrap()
}

async fn voice(lab: &Lab, bytes: Arc<[u8]>) -> (Thinking, Arc<dyn Harness>) {
    lab.host.install(bytes).await.unwrap();
    let address = (
        wordperch_plugins::SERVICE_ADDRESS.to_owned(),
        "http://127.0.0.1:1".to_owned(),
    );
    lab.host.configure(TALK, &[address]).await.unwrap();
    let asked = ["text:read".to_owned(), "network:service".to_owned()];
    lab.host.approve(TALK, &asked).await.unwrap();
    let format = lab.host.voices().pop().unwrap().format;
    (format.spec.thinking.unwrap_or_default(), format.harness)
}

async fn told(session: &mut Box<dyn Session>, message: Value) -> Vec<Output> {
    session.handle(Input::Line(message.to_string())).await.unwrap()
}

fn question() -> Operation {
    Operation::Task(Task {
        name: "ask".into(),
        prompt: "Who has the key?".into(),
        ..Task::default()
    })
}

fn thought(text: &str, last: bool) -> Output {
    let text = text.to_owned();
    Output::Reasoning { text, last }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_built_with_the_kit_before_thinking_still_answers_and_shows_its_steps() {
    let lab = Lab::new(|_| {});
    let loaded = agent(&lab, kept(AGENT)).await;
    assert_eq!(loaded.thinking(OperationKind::Task), Thinking::Steps);
    let (mut session, first) = loaded.harness.open(question()).await.unwrap();
    assert!(
        matches!(first.as_slice(), [Output::Write(line)] if line.contains("Who has the key?")),
        "{first:?}"
    );
    let newer = json!({"kind": "thought", "text": "Looking.", "last": true});
    assert_eq!(told(&mut session, newer).await, []);
    let piece = told(&mut session, json!({"kind": "piece", "text": "Jory."})).await;
    assert!(
        matches!(piece.as_slice(), [Output::Answer { text, .. }] if text == "Jory."),
        "{piece:?}"
    );
    let ended = told(&mut session, json!({"kind": "done"})).await;
    let [Output::Ended(Outcome::Finished(text))] = ended.as_slice() else {
        panic!("{ended:?}")
    };
    assert_eq!(text, "Jory.");
    assert_eq!(
        session.allowance(),
        None,
        "it was built before a plan could be reported"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_voice_built_with_the_kit_before_thinking_still_talks_and_shows_its_steps() {
    let lab = Lab::new(|_| {});
    let (thinking, harness) = voice(&lab, kept(TALK)).await;
    assert_eq!(thinking, Thinking::Steps);
    let (mut session, _) = harness
        .open(Operation::Conversation(Conversation::default()))
        .await
        .unwrap();
    let ready = told(&mut session, json!({"is": "ready"})).await;
    assert_eq!(ready, [Output::Started(None)]);
    let newer = json!({"is": "thought", "answer": 1, "text": "Looking.", "last": true});
    assert_eq!(told(&mut session, newer).await, []);
    let words = json!({"is": "words", "answer": 1, "text": "Jory.", "last": true});
    let said = told(&mut session, words).await;
    assert!(
        matches!(said.as_slice(), [Output::Answer { answer: 1, text, last: true }] if text == "Jory."),
        "{said:?}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_same_samples_built_today_say_what_their_thinking_is() {
    let lab = Lab::new(|_| {});
    let loaded = agent(&lab, todays(AGENT)).await;
    assert_eq!(loaded.thinking(OperationKind::Task), Thinking::Full);
    let (mut session, _) = loaded.harness.open(question()).await.unwrap();
    let line = json!({"kind": "thought", "text": "Looking.", "last": true});
    assert_eq!(told(&mut session, line).await, [thought("Looking.", true)]);
    let (thinking, _) = voice(&lab, todays(TALK)).await;
    assert_eq!(thinking, Thinking::Summary);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_voices_thinking_passes_only_while_work_runs_and_never_after_an_interruption() {
    let lab = Lab::new(|_| {});
    let (_, harness) = voice(&lab, todays(TALK)).await;
    let (mut session, _) = harness
        .open(Operation::Conversation(Conversation::default()))
        .await
        .unwrap();
    told(&mut session, json!({"is": "ready"})).await;
    let thinks = |answer: u32| json!({"is": "thought", "answer": answer, "text": "Looking.", "last": false});
    let works = |answer: u32, last: bool| json!({"is": "work", "answer": answer, "last": last});
    assert_eq!(told(&mut session, thinks(1)).await, [], "nothing is being worked on");
    let started = told(&mut session, works(1, false)).await;
    assert!(
        matches!(
            started.as_slice(),
            [Output::Work {
                state: WorkState::Started,
                ..
            }]
        ),
        "{started:?}"
    );
    assert_eq!(told(&mut session, thinks(1)).await, [thought("Looking.", false)]);
    told(&mut session, works(1, true)).await;
    assert_eq!(told(&mut session, thinks(1)).await, [], "the work is over");
    told(&mut session, works(2, false)).await;
    session.handle(Input::Interrupt).await.unwrap();
    assert_eq!(told(&mut session, thinks(2)).await, [], "the reader talked over it");
    assert_eq!(told(&mut session, works(3, false)).await.len(), 1);
    assert_eq!(
        told(&mut session, thinks(3)).await,
        [],
        "still quiet until the reader speaks"
    );
    session.handle(Input::Text("Go on.".into())).await.unwrap();
    told(&mut session, works(4, false)).await;
    assert_eq!(told(&mut session, thinks(4)).await, [thought("Looking.", false)]);
}
