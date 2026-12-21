#![expect(clippy::unwrap_used, reason = "tests stop at the first failure")]

use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};
use wordperch_plugins::harness::{
    Bounds, Conversation, Fault, Input, Operation, OperationKind, Outcome, Output, Problem, Session, Translator,
};

fn fixture(path: &str) -> Vec<u8> {
    let plugins = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins");
    std::fs::read(plugins.join(path)).unwrap()
}

fn translator(name: &str) -> Translator {
    Translator::new(&fixture(&format!("fixtures/{name}/{name}.wasm")), Bounds::default()).unwrap()
}

fn talk() -> Operation {
    Operation::Conversation(Conversation {
        instructions: "Answer from the passage.".into(),
        context: "Jory keeps the key.".into(),
        language: "en".into(),
        model: None,
        actions: vec!["bookmark".into()],
    })
}

fn line(value: &Value) -> Input {
    Input::Line(value.to_string())
}

fn notice(name: &str, mut params: Value) -> Input {
    params.as_object_mut().unwrap().insert("threadId".into(), json!("t1"));
    line(&json!({"method": format!("thread/realtime/{name}"), "params": params}))
}

fn sound(item: &str) -> Input {
    let audio = json!({"data": "AQACAA==", "sampleRate": 24000, "numChannels": 1, "itemId": item});
    notice("outputAudio/delta", json!({"audio": audio}))
}

fn answers(outputs: &[Output]) -> Vec<u32> {
    outputs
        .iter()
        .map(|output| {
            let audio = if let Output::Audio(audio) = output {
                Some(audio)
            } else {
                None
            };
            audio.unwrap().answer
        })
        .collect()
}

async fn opened(translator: &Translator) -> Session {
    let (mut session, first) = translator.open(&talk()).await.unwrap();
    assert!(matches!(first.as_slice(), [Output::Write(line)] if line.contains("initialize")));
    for result in [
        json!({}),
        json!({"account": {"type": "chatgpt"}}),
        json!({"thread": {"id": "t1"}}),
        json!({}),
    ]
    .into_iter()
    .zip(1..)
    .map(|(result, id)| json!({"id": id, "result": result}))
    {
        session.handle(&line(&result)).await.unwrap();
    }
    let started = session.handle(&notice("started", json!({}))).await.unwrap();
    assert!(matches!(started.as_slice(), [Output::Started(None)]));
    session
}

#[tokio::test]
async fn one_instance_holds_a_conversation_and_late_sound_is_dropped() {
    let translator = translator("codex-voice");
    let support = translator.describe().await.unwrap();
    assert_eq!(support.operations, [OperationKind::Conversation]);
    let mut session = opened(&translator).await;
    let sent = session.handle(&Input::Audio(vec![1, 0])).await.unwrap();
    assert!(matches!(sent.as_slice(), [Output::Write(line)] if line.contains("appendAudio")));
    assert_eq!(answers(&session.handle(&sound("a")).await.unwrap()), [1]);
    assert!(session.handle(&Input::Interrupt).await.unwrap().is_empty());
    assert!(session.handle(&sound("a")).await.unwrap().is_empty());
    session.handle(&Input::Text("And who else?".into())).await.unwrap();
    assert!(session.handle(&sound("a")).await.unwrap().is_empty());
    assert_eq!(answers(&session.handle(&sound("b")).await.unwrap()), [2]);
    session.handle(&Input::Stop).await.unwrap();
    let ended = session.handle(&notice("closed", json!({}))).await.unwrap();
    assert!(matches!(ended.as_slice(), [Output::Ended(Outcome::Finished(_))]));
    assert!(!session.is_open());
    assert_eq!(session.handle(&sound("b")).await.unwrap_err(), Fault::Ended);
}

#[tokio::test]
async fn the_host_drops_a_stopped_answer_whatever_the_translator_does() {
    let (mut session, _) = translator("harness-lab").open(&talk()).await.unwrap();
    let speak = Input::Audio(vec![1, 0]);
    assert_eq!(answers(&session.handle(&speak).await.unwrap()), [1]);
    session.handle(&Input::Interrupt).await.unwrap();
    assert!(
        session.handle(&speak).await.unwrap().is_empty(),
        "the lab keeps sending answer 1"
    );
}

#[tokio::test]
async fn a_program_failure_ends_the_session_in_wordperchs_words() {
    let mut session = opened(&translator("codex-voice")).await;
    let ended = session
        .handle(&notice("error", json!({"message": "401 for ada@example.org"})))
        .await
        .unwrap();
    let [Output::Ended(Outcome::Failed(failure))] = ended.as_slice() else {
        panic!("{ended:?}")
    };
    assert_eq!(failure.problem, Problem::SignedOut);
    assert!(!format!("{failure:?}").contains("ada"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_misbehaving_translator_ends_only_its_own_session() {
    let lab = translator("harness-lab");
    let (mut neighbour, _) = lab.open(&talk()).await.unwrap();
    for (wish, expected) in [
        ("trap", Fault::Stopped),
        ("loop", Fault::TooSlow),
        ("grow", Fault::Stopped),
        ("flood", Fault::TooMuch),
    ] {
        let (mut session, _) = lab.open(&talk()).await.unwrap();
        let fault = session.handle(&Input::Text(wish.into())).await.unwrap_err();
        assert_eq!(fault, expected, "{wish}");
        assert!(!session.is_open());
        assert_eq!(session.handle(&Input::Stop).await.unwrap_err(), Fault::Ended);
        let heard = neighbour.handle(&Input::Audio(vec![1, 0])).await.unwrap();
        assert_eq!(answers(&heard), [1], "after {wish}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn a_looping_translator_lets_other_sessions_talk_on_the_same_thread() {
    let bounds = Bounds {
        fuel: u64::MAX,
        message: Duration::from_millis(500),
        ..Bounds::default()
    };
    let lab = Translator::new(&fixture("fixtures/harness-lab/harness-lab.wasm"), bounds).unwrap();
    let (mut looping, _) = lab.open(&talk()).await.unwrap();
    let (mut healthy, _) = lab.open(&talk()).await.unwrap();
    let stuck = tokio::spawn(async move { looping.handle(&Input::Text("loop".into())).await });
    let mut served = 0;
    while !stuck.is_finished() {
        assert_eq!(healthy.handle(&Input::Audio(vec![1, 0])).await.unwrap().len(), 1);
        served += 1;
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    assert_eq!(stuck.await.unwrap().unwrap_err(), Fault::TooSlow);
    assert!(served >= 5, "{served} messages while the other looped");
}

#[tokio::test]
async fn nothing_follows_the_end_and_oversized_lines_are_refused() {
    let lab = translator("harness-lab");
    let (mut session, _) = lab.open(&talk()).await.unwrap();
    let outputs = session.handle(&Input::Text("after the end".into())).await.unwrap();
    assert!(matches!(outputs.as_slice(), [Output::Ended(_)]));
    let (mut session, _) = lab.open(&talk()).await.unwrap();
    let huge = Input::Line("x".repeat((1 << 20) + 1));
    assert_eq!(session.handle(&huge).await.unwrap_err(), Fault::TooMuch);
}

#[test]
fn a_component_that_imports_anything_is_not_a_translator() {
    for other in [
        "fixtures/greeter-v1/greeter-v1.wasm",
        "samples/hello-library/hello-library.wasm",
    ] {
        let refusal = Translator::new(&fixture(other), Bounds::default()).unwrap_err();
        assert!(
            refusal.to_string().contains("it imports wordperch:plugin/"),
            "{refusal}"
        );
    }
}
