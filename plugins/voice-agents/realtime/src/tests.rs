use serde_json::{Value, json};
use wordperch_harness::bench::Bench;
use wordperch_harness::rehearsal::{Rehearsal, Rehearsed, now};
use wordperch_harness::{Conversation, Input, Operation, Output, Problem, VoiceSpec, checks};

use crate::Realtime;
use crate::service::{Voices, greeting};

fn spec() -> VoiceSpec {
    let manifest: Value = serde_json::from_str(include_str!("../plugin.json")).unwrap_or_default();
    let spec: Result<VoiceSpec, _> = serde_json::from_value(manifest["voice"].clone());
    assert_eq!(spec.as_ref().map(VoiceSpec::problems).ok(), Some(Vec::new()));
    spec.unwrap_or_else(|error| unreachable!("the manifest's voice section reads: {error}"))
}

fn greeted(operation: Operation, session: &Value) -> Bench<Realtime> {
    let mut bench = Bench::with(spec().protocol, String::new(), operation);
    bench.line(session);
    bench
}

fn conversation(voice: Option<&str>) -> Operation {
    Operation::Conversation(Conversation {
        instructions: "Answer from the passage.".into(),
        context: "Jory keeps the key.".into(),
        language: "en".into(),
        model: None,
        voice: voice.map(str::to_owned),
        offer: None,
        actions: Vec::new(),
    })
}

fn talking() -> Bench<Realtime> {
    let mut bench = greeted(conversation(None), &greeting());
    bench.line(&json!({"type": "session.updated"}));
    assert_eq!(bench.outputs, [Output::Started(None)]);
    bench.outputs.clear();
    bench
}

fn sound(response: &str) -> Value {
    json!({"type": "response.audio.delta", "response_id": response, "delta": "AQACAA=="})
}

fn created(response: &str) -> Value {
    json!({"type": "response.created", "response": {"id": response}})
}

fn numbers(bench: &Bench<Realtime>) -> Vec<u32> {
    let sounds = bench.outputs.iter().filter_map(|output| {
        if let Output::Audio(sound) = output {
            Some(sound.answer)
        } else {
            None
        }
    });
    sounds.collect()
}

mod live_voice {
    use super::*;

    fn agent() -> impl checks::Agent {
        Rehearsed {
            actions: spec().actions,
            typed: spec().typed,
            open: |operation| Rehearsal::new(greeted(operation, &greeting()), Voices::default()),
        }
    }

    wordperch_harness::voice_agent_checks!(std::future::ready(agent()), now);
}

#[test]
fn both_shapes_of_the_session_settings_are_spoken() {
    let new = greeted(conversation(Some("alto")), &greeting());
    let old = json!({"type": "session.created", "session": {"modalities": ["text", "audio"], "voice": "x"}});
    let old = greeted(conversation(Some("alto")), &old);
    assert_eq!((new.refused.len(), old.refused.len()), (0, 0));
    let at = |bench: &Bench<Realtime>, at: &str| bench.written.first().and_then(|line| line.pointer(at).cloned());
    assert_eq!(at(&new, "/session/audio/output/voice"), Some(json!("alto")));
    assert_eq!(at(&old, "/session/voice"), Some(json!("alto")));
    assert_eq!(at(&old, "/session/input_audio_format"), Some(json!("pcm16")));
}

#[test]
fn stopping_an_answer_tells_the_service_and_late_sound_is_dropped() {
    let mut talk = talking();
    talk.handle(Input::Text("One?".into()));
    talk.line(&created("a"));
    talk.line(&sound("a"));
    talk.handle(Input::Interrupt);
    assert_eq!(
        talk.written.last(),
        Some(&json!({"type": "response.cancel", "response_id": "a"}))
    );
    talk.handle(Input::Text("Two?".into()));
    talk.line(&sound("a"));
    talk.line(&created("b"));
    talk.line(&sound("a"));
    talk.line(&sound("b"));
    assert_eq!(numbers(&talk), [1, 2]);
    assert_eq!(talk.refused, Vec::<String>::new());
}

#[test]
fn an_answer_stopped_before_it_began_is_cancelled_when_it_does() {
    let mut talk = talking();
    talk.handle(Input::Text("One?".into()));
    talk.handle(Input::Interrupt);
    talk.handle(Input::Text("Two?".into()));
    talk.line(&created("a"));
    assert_eq!(
        talk.written.last(),
        Some(&json!({"type": "response.cancel", "response_id": "a"}))
    );
    talk.line(&sound("a"));
    talk.line(&created("b"));
    talk.line(&sound("b"));
    assert_eq!(numbers(&talk), [1]);
}

#[test]
fn an_answer_waits_for_the_question_it_answers() {
    let mut talk = talking();
    talk.handle(Input::Audio(vec![1, 0]));
    talk.line(&json!({"type": "input_audio_buffer.committed", "item_id": "i"}));
    talk.line(&created("a"));
    talk.line(&sound("a"));
    assert_eq!(talk.outputs, [], "the reader's words come first");
    talk.line(
        &json!({"type": "conversation.item.input_audio_transcription.completed", "item_id": "i",
        "transcript": "Who?"}),
    );
    assert!(matches!(talk.outputs.as_slice(), [Output::Heard(heard), Output::Audio(_)] if heard.last));
}

#[test]
fn a_service_that_writes_down_nothing_still_answers() {
    let mut talk = talking();
    talk.handle(Input::Audio(vec![1, 0]));
    talk.line(&json!({"type": "input_audio_buffer.committed", "item_id": "i"}));
    talk.line(&created("a"));
    talk.line(&sound("a"));
    talk.line(&json!({"type": "response.done", "response": {"id": "a", "status": "completed"}}));
    assert!(matches!(talk.outputs.as_slice(), [Output::Heard(heard), Output::Audio(_)] if heard.last));
}

#[test]
fn a_split_sample_is_joined() {
    let mut talk = talking();
    talk.handle(Input::Text("One?".into()));
    talk.line(&created("a"));
    talk.line(&json!({"type": "response.output_audio.delta", "delta": "AQAC"}));
    talk.line(&json!({"type": "response.output_audio.delta", "delta": "AA=="}));
    let pcm = talk.outputs.iter().filter_map(|output| {
        if let Output::Audio(sound) = output {
            Some(sound.pcm.clone())
        } else {
            None
        }
    });
    assert_eq!(pcm.collect::<Vec<_>>(), [vec![1, 0], vec![2, 0]]);
}

#[test]
fn refusals_become_wordperchs_categories_without_the_services_words() {
    for (code, problem) in [
        ("invalid_api_key", Problem::Account),
        ("insufficient_quota", Problem::Credit),
        ("model_not_found", Problem::Failed),
        ("something_else", Problem::Failed),
    ] {
        let mut bench = Bench::<Realtime>::with(spec().protocol, String::new(), conversation(None));
        bench.line(&json!({"type": "error", "error": {"code": code, "message": "key sk-secret of ada@example.org"}}));
        let failure = bench.ending().and_then(Result::err);
        assert_eq!(failure.map(|failure| failure.problem), Some(problem), "{code}");
        assert!(!format!("{failure:?}").contains("secret"));
    }
    let mut talk = talking();
    talk.line(&json!({"type": "error", "error": {"code": "response_cancel_not_active"}}));
    assert!(talk.is_open(), "a harmless error doesn't end the talk");
}
