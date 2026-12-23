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

fn delta(response: &str, bytes: usize) -> Value {
    use base64::Engine as _;
    let sound = base64::engine::general_purpose::STANDARD.encode(vec![1; bytes]);
    json!({"type": "response.output_audio.delta", "response_id": response, "item_id": format!("said-{response}"),
        "content_index": 0, "delta": sound})
}

fn started(item: &str) -> Value {
    json!({"type": "input_audio_buffer.speech_started", "item_id": item})
}

fn committed(item: &str) -> Value {
    json!({"type": "input_audio_buffer.committed", "item_id": item})
}

fn asked(talk: &mut Bench<Realtime>, item: &str, response: &str) {
    talk.line(&started(item));
    talk.line(&committed(item));
    talk.line(
        &json!({"type": "conversation.item.input_audio_transcription.completed", "item_id": item,
        "transcript": "Why?"}),
    );
    talk.line(&created(response));
}

fn kinds(talk: &Bench<Realtime>) -> Vec<&str> {
    talk.written.iter().filter_map(|sent| sent["type"].as_str()).collect()
}

#[test]
fn talking_over_an_answer_cuts_it_to_what_was_heard() {
    let mut talk = talking();
    asked(&mut talk, "i", "a");
    talk.line(&delta("a", 480_000));
    talk.handle(Input::Audio(vec![0; 96_000]));
    talk.outputs.clear();
    talk.line(&started("j"));
    assert!(
        matches!(talk.outputs.as_slice(), [Output::Heard(heard)] if heard.turn == 2 && heard.text.is_empty() && !heard.last),
        "the reader's turn begins with the first sound of it: {:?}",
        talk.outputs
    );
    assert_eq!(
        talk.written.last(),
        Some(
            &json!({"type": "conversation.item.truncate", "item_id": "said-a", "content_index": 0,
            "audio_end_ms": 2_000})
        )
    );
    talk.line(&delta("a", 960));
    talk.line(&json!({"type": "response.done", "response": {"id": "a", "status": "cancelled"}}));
    assert_eq!(
        numbers(&talk),
        Vec::<u32>::new(),
        "late sound of the answer talked over"
    );
    talk.line(&committed("j"));
    talk.line(&created("b"));
    talk.line(&delta("b", 960));
    talk.line(
        &json!({"type": "conversation.item.input_audio_transcription.completed", "item_id": "j",
        "transcript": "Wait."}),
    );
    assert_eq!(numbers(&talk), [2]);
    assert!(
        !kinds(&talk).contains(&"response.cancel"),
        "the service had stopped by itself"
    );
    assert_eq!(talk.refused, Vec::<String>::new());
}

#[test]
fn a_service_that_talks_on_is_told_to_stop_once_the_reader_has_finished() {
    let mut talk = talking();
    asked(&mut talk, "i", "a");
    talk.line(&delta("a", 960));
    talk.line(&started("j"));
    assert!(!kinds(&talk).contains(&"response.cancel"));
    talk.line(&committed("j"));
    assert_eq!(
        talk.written.last(),
        Some(&json!({"type": "response.cancel", "response_id": "a"}))
    );
    talk.line(&json!({"type": "error", "error": {"code": "response_cancel_not_active"}}));
    assert!(talk.is_open());
}

#[test]
fn a_first_question_written_down_after_the_second_began_is_kept() {
    let mut talk = talking();
    talk.line(&started("i"));
    talk.line(&committed("i"));
    talk.line(&created("a"));
    talk.line(&delta("a", 960));
    talk.line(&started("j"));
    talk.line(
        &json!({"type": "conversation.item.input_audio_transcription.completed", "item_id": "i",
        "transcript": "First."}),
    );
    let heard: Vec<_> = talk
        .outputs
        .iter()
        .filter_map(|output| {
            if let Output::Heard(heard) = output {
                Some((heard.turn, heard.text.as_str(), heard.last))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(heard, [(1, "", false), (2, "", false), (1, "First.", true)]);
    assert_eq!(
        numbers(&talk),
        Vec::<u32>::new(),
        "its answer was talked over before a sound"
    );
}

#[test]
fn turn_taking_follows_what_the_service_says_it_does() {
    let turns = |session: Value, at: &str| {
        let bench = greeted(
            conversation(None),
            &json!({"type": "session.created", "session": session}),
        );
        assert_eq!(bench.refused, Vec::<String>::new());
        bench.written.first().and_then(|line| line.pointer(at).cloned())
    };
    let new = "/session/audio/input/turn_detection";
    let plain = json!({"type": "server_vad", "create_response": true, "interrupt_response": true});
    assert_eq!(turns(json!({"audio": {}}), new), Some(plain.clone()));
    assert_eq!(
        turns(
            json!({"audio": {"input": {"turn_detection": {"type": "semantic_vad"}}}}),
            new
        ),
        Some(json!({"type": "semantic_vad", "eagerness": "auto", "create_response": true, "interrupt_response": true}))
    );
    let old = "/session/turn_detection";
    let older = |turns: Value| json!({"modalities": ["audio"], "turn_detection": turns});
    assert_eq!(
        turns(older(json!({"type": "server_vad"})), old),
        Some(json!({"type": "server_vad"}))
    );
    assert_eq!(
        turns(older(json!({"type": "server_vad", "interrupt_response": false})), old),
        Some(plain)
    );
}

#[test]
fn an_answer_waits_for_the_question_it_answers() {
    let mut talk = talking();
    talk.handle(Input::Audio(vec![1, 0]));
    talk.line(&json!({"type": "input_audio_buffer.committed", "item_id": "i"}));
    talk.line(&created("a"));
    talk.line(&sound("a"));
    assert!(
        matches!(talk.outputs.as_slice(), [Output::Heard(begun)] if begun.text.is_empty() && !begun.last),
        "the reader's words come first: {:?}",
        talk.outputs
    );
    talk.line(
        &json!({"type": "conversation.item.input_audio_transcription.completed", "item_id": "i",
        "transcript": "Who?"}),
    );
    assert!(
        matches!(talk.outputs.as_slice(), [Output::Heard(begun), Output::Heard(heard), Output::Audio(_)]
        if !begun.last && heard.last)
    );
}

#[test]
fn a_service_that_writes_down_nothing_still_answers() {
    let mut talk = talking();
    talk.handle(Input::Audio(vec![1, 0]));
    talk.line(&json!({"type": "input_audio_buffer.committed", "item_id": "i"}));
    talk.line(&created("a"));
    talk.line(&sound("a"));
    talk.line(&json!({"type": "response.done", "response": {"id": "a", "status": "completed"}}));
    assert!(
        matches!(talk.outputs.as_slice(), [Output::Heard(begun), Output::Heard(heard), Output::Audio(_)]
        if !begun.last && heard.last)
    );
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
