#![expect(clippy::unwrap_used, reason = "tests stop at the first failure")]

use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};
use wasmtime::component::Component;
use wordperch_harness_api::{
    Conversation, Fault, Harness as _, Input, Operation, OperationKind, Outcome, Output, Problem, Session as _,
    contract,
};
use wordperch_plugins::harness::{Bounds, Refusal, Session, Translator};

fn fixture(path: &str) -> Vec<u8> {
    let plugins = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins");
    std::fs::read(plugins.join(path)).unwrap()
}

fn compiled(bytes: &[u8], bounds: Bounds) -> Result<Translator, Refusal> {
    let engine = wordperch_plugins::engine::ticking().unwrap();
    let component = Component::new(&engine, bytes).unwrap();
    Translator::of(engine, &component, bounds)
}

fn translator(name: &str) -> Translator {
    let path = if name == "harness-lab" {
        "fixtures/harness-lab/harness-lab.wasm".to_owned()
    } else {
        format!("shelf/wordperch-{name}.wasm")
    };
    compiled(&fixture(&path), Bounds::default()).unwrap()
}

fn talk() -> Operation {
    Operation::Conversation(Conversation {
        instructions: "Answer from the passage.".into(),
        context: "Jory keeps the key.".into(),
        language: "en".into(),
        model: None,
        voice: None,
        offer: None,
        actions: vec!["bookmark".into()],
        ..Conversation::default()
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
            let number = if let Output::Audio { answer, .. } = output {
                Some(*answer)
            } else {
                None
            };
            number.unwrap()
        })
        .collect()
}

async fn opened(translator: &Translator) -> Session {
    let (mut session, first) = translator.begin(talk()).await.unwrap();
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
        session.feed(line(&result)).await.unwrap();
    }
    let started = session.feed(notice("started", json!({}))).await.unwrap();
    assert!(matches!(started.as_slice(), [Output::Started(None)]));
    session
}

#[tokio::test]
async fn one_instance_holds_a_conversation_and_late_sound_is_dropped() {
    let translator = translator("codex");
    let support = translator.support().await.unwrap();
    assert!(support.operations.contains(&OperationKind::Conversation));
    let mut session = opened(&translator).await;
    let sent = session.feed(Input::Audio(vec![1, 0])).await.unwrap();
    assert!(matches!(sent.as_slice(), [Output::Write(line)] if line.contains("appendAudio")));
    assert_eq!(answers(&session.feed(sound("a")).await.unwrap()), [1]);
    assert_eq!(session.feed(Input::Interrupt).await.unwrap(), []);
    assert_eq!(session.feed(sound("a")).await.unwrap(), []);
    session.feed(Input::Text("And who else?".into())).await.unwrap();
    assert_eq!(session.feed(sound("a")).await.unwrap(), []);
    assert_eq!(answers(&session.feed(sound("b")).await.unwrap()), [2]);
    session.feed(Input::Stop).await.unwrap();
    let ended = session.feed(notice("closed", json!({}))).await.unwrap();
    assert!(matches!(ended.as_slice(), [Output::Ended(Outcome::Finished(_))]));
    assert!(!session.is_open());
    assert_eq!(session.feed(sound("b")).await.unwrap_err(), Fault::Ended);
}

#[tokio::test]
async fn the_host_drops_a_stopped_answer_whatever_the_translator_does() {
    let (mut session, _) = translator("harness-lab").begin(talk()).await.unwrap();
    let speak = Input::Audio(vec![1, 0]);
    assert_eq!(answers(&session.feed(speak.clone()).await.unwrap()), [1]);
    session.feed(Input::Interrupt).await.unwrap();
    assert!(
        session.feed(speak.clone()).await.unwrap().is_empty(),
        "the lab keeps sending answer 1"
    );
}

#[tokio::test]
async fn a_program_failure_ends_the_session_in_wordperchs_words() {
    let mut session = opened(&translator("codex")).await;
    let ended = session
        .feed(notice("error", json!({"message": "401 for ada@example.org"})))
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
    let (mut neighbour, _) = lab.begin(talk()).await.unwrap();
    for (wish, expected) in [
        ("trap", Fault::Stopped),
        ("loop", Fault::TooSlow),
        ("grow", Fault::Stopped),
        ("flood", Fault::TooMuch),
    ] {
        let (mut session, _) = lab.begin(talk()).await.unwrap();
        let fault = session.feed(Input::Text(wish.into())).await.unwrap_err();
        assert_eq!(fault, expected, "{wish}");
        assert!(!session.is_open());
        assert_eq!(session.feed(Input::Stop).await.unwrap_err(), Fault::Ended);
        let heard = neighbour.feed(Input::Audio(vec![1, 0])).await.unwrap();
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
    let lab = compiled(&fixture("fixtures/harness-lab/harness-lab.wasm"), bounds).unwrap();
    let (mut looping, _) = lab.begin(talk()).await.unwrap();
    let (mut healthy, _) = lab.begin(talk()).await.unwrap();
    let stuck = tokio::spawn(async move { looping.feed(Input::Text("loop".into())).await });
    let mut served = 0;
    while !stuck.is_finished() {
        assert_eq!(healthy.feed(Input::Audio(vec![1, 0])).await.unwrap().len(), 1);
        served += 1;
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    assert_eq!(stuck.await.unwrap().unwrap_err(), Fault::TooSlow);
    assert!(served >= 5, "{served} messages while the other looped");
}

#[tokio::test]
async fn nothing_follows_the_end_and_oversized_lines_are_refused() {
    let lab = translator("harness-lab");
    let (mut session, _) = lab.begin(talk()).await.unwrap();
    let outputs = session.feed(Input::Text("after the end".into())).await.unwrap();
    assert!(matches!(outputs.as_slice(), [Output::Ended(_)]));
    let (mut session, _) = lab.begin(talk()).await.unwrap();
    let huge = Input::Line("x".repeat((1 << 20) + 1));
    assert_eq!(session.feed(huge).await.unwrap_err(), Fault::TooMuch);
}

#[test]
fn a_component_that_imports_anything_is_not_a_translator() {
    for other in [
        "fixtures/greeter-v1/greeter-v1.wasm",
        "samples/hello-assistant/hello-assistant.wasm",
    ] {
        let refusal = compiled(&fixture(other), Bounds::default()).unwrap_err();
        assert!(
            refusal.to_string().contains("it imports wordperch:plugin/"),
            "{refusal}"
        );
    }
}

#[tokio::test]
async fn the_samples_keep_the_harness_contract() {
    for name in ["opencode", "codex", "claude", "antigravity", "harness-lab"] {
        let harness = translator(name);
        contract::it_describes_what_it_can_do(&harness).await;
        contract::it_refuses_an_operation_it_does_not_support(&harness).await;
        contract::a_program_that_exits_early_ends_the_session_as_a_failure(&harness).await;
        contract::a_stopped_session_ends_once_its_program_has(&harness).await;
        contract::lines_it_does_not_know_are_not_fatal_to_wordperch(&harness).await;
    }
}
