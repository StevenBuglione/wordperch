use serde_json::{Value, json};
use wordperch_harness::bench::Bench;
use wordperch_harness::rehearsal::{Rehearsal, Rehearsed, now};
use wordperch_harness::{
    Conversation, FunctionCall, FunctionResult, Input, Operation, Output, Problem, Tools, VoiceFunction, VoiceSpec,
    checks,
};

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
        functions: Vec::new(),
        tools: Tools {
            server: "wordperch".into(),
            url: String::new(),
            token: String::new(),
            names: Vec::new(),
        },
        work: String::new(),
        earlier: Vec::new(),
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

const SCHEMA: &str = r#"{"type":"object","properties":{"words":{"type":"string"}}}"#;

fn showing(session: &Value) -> Bench<Realtime> {
    let tool = |name: &str, waits| VoiceFunction {
        name: name.into(),
        description: "Puts a picture up.".into(),
        parameters: SCHEMA.into(),
        waits,
    };
    let asked = Conversation {
        instructions: "Answer from the passage.".into(),
        context: "Jory keeps the key.".into(),
        language: "en".into(),
        actions: vec!["bookmark".into()],
        functions: vec![tool("show", false), tool("change", false), tool("ask_agent", true)],
        ..conversation_defaults()
    };
    let mut bench = greeted(Operation::Conversation(asked), session);
    bench.line(&json!({"type": "session.updated"}));
    bench.outputs.clear();
    bench
}

fn conversation_defaults() -> Conversation {
    Conversation {
        instructions: String::new(),
        context: String::new(),
        language: String::new(),
        model: None,
        voice: None,
        offer: None,
        actions: Vec::new(),
        functions: Vec::new(),
        tools: Tools {
            server: "wordperch".into(),
            url: String::new(),
            token: String::new(),
            names: Vec::new(),
        },
        work: String::new(),
        earlier: Vec::new(),
    }
}

fn called(response: &str, name: &str, arguments: &str) -> Value {
    json!({"type": "response.output_item.done", "response_id": response, "item": {"type": "function_call",
        "name": name, "call_id": "call-9", "arguments": arguments}})
}

fn said(response: &str, words: &str) -> Value {
    json!({"type": "response.output_audio_transcript.delta", "response_id": response, "delta": words})
}

fn over(response: &str) -> Value {
    json!({"type": "response.done", "response": {"id": response, "status": "completed"}})
}

fn pictures(bench: &Bench<Realtime>) -> Vec<FunctionCall> {
    let shown = bench.outputs.iter().filter_map(|output| {
        if let Output::Called(picture) = output {
            Some(picture.clone())
        } else {
            None
        }
    });
    shown.collect()
}

fn follow_ups(bench: &Bench<Realtime>) -> usize {
    kinds(bench).iter().filter(|kind| **kind == "response.create").count()
}

#[test]
fn the_show_functions_reach_the_service_as_wordperch_wrote_them() {
    let older = json!({"type": "session.created", "session": {"modalities": ["text", "audio"]}});
    for session in [greeting(), older] {
        let talk = showing(&session);
        assert_eq!(talk.refused, Vec::<String>::new());
        let tools = talk.written.first().and_then(|line| line.pointer("/session/tools"));
        let names: Vec<_> = tools
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|tool| tool["name"].as_str())
            .collect();
        assert_eq!(names, ["bookmark", "show", "change", "ask_agent"]);
        let schema: Value = serde_json::from_str(SCHEMA).unwrap_or_default();
        assert_eq!(tools.and_then(|tools| tools.pointer("/1/parameters")), Some(&schema));
    }
}

#[test]
fn a_picture_shown_while_talking_needs_no_second_reply() {
    let mut talk = showing(&greeting());
    asked(&mut talk, "i", "a");
    let arguments = r#"{"words":"keeps the key"}"#;
    talk.line(&said("a", "Jory keeps the key."));
    talk.line(&json!({"type": "response.function_call_arguments.delta", "response_id": "a", "delta": "{\"wor"}));
    assert_eq!(pictures(&talk), [], "half a picture is never passed on");
    talk.line(&called("a", "show", arguments));
    talk.line(&over("a"));
    assert_eq!(
        pictures(&talk),
        [FunctionCall {
            answer: 1,
            call: "call-9".into(),
            name: "show".into(),
            arguments: arguments.into()
        }]
    );
    assert_eq!(follow_ups(&talk), 0, "the agent would say it all again");
    assert!(matches!(talk.outputs.last(), Some(Output::Answer(whole)) if whole.last));
    assert_eq!(talk.refused, Vec::<String>::new());
}

#[test]
fn a_picture_without_a_word_is_followed_by_the_words_a_few_times_at_most() {
    let mut talk = showing(&greeting());
    asked(&mut talk, "i", "a");
    for response in ["a", "b", "c", "d"] {
        talk.line(&created(response));
        talk.line(&called(response, "show", "{}"));
        talk.line(&over(response));
    }
    assert_eq!(follow_ups(&talk), 3);
    let mut talk = showing(&greeting());
    asked(&mut talk, "i", "a");
    talk.line(&called("a", "show", "{}"));
    talk.line(&over("a"));
    talk.line(&created("b"));
    talk.line(&said("b", "Jory keeps it."));
    talk.line(&over("b"));
    assert_eq!(follow_ups(&talk), 1);
    assert!(
        matches!(talk.outputs.last(), Some(Output::Answer(whole)) if whole.last && whole.answer == 1),
        "the picture and its words are one answer"
    );
}

#[test]
fn a_picture_of_an_answer_talked_over_is_dropped_and_a_bookmark_still_asks() {
    let mut talk = showing(&greeting());
    asked(&mut talk, "i", "a");
    talk.line(&delta("a", 960));
    talk.line(&started("j"));
    talk.line(&called("a", "show", "{}"));
    assert_eq!(pictures(&talk), []);
    let mut talk = showing(&greeting());
    asked(&mut talk, "i", "a");
    talk.line(&called("a", "bookmark", "{}"));
    talk.line(&over("a"));
    assert!(talk.outputs.iter().any(|output| matches!(output, Output::Proposed(_))));
    assert_eq!(follow_ups(&talk), 1);
}

#[test]
fn what_the_reader_touched_is_told_quietly() {
    let mut talk = showing(&greeting());
    let before = talk.written.len();
    talk.handle(Input::Noticed("The reader tapped Jory.".into()));
    let told: Vec<_> = talk.written.iter().skip(before).collect();
    assert!(
        matches!(told.as_slice(), [one] if one["type"] == "conversation.item.create"
            && one["item"]["content"][0]["text"] == "The reader tapped Jory."),
        "one note and no request for an answer: {told:?}"
    );
    assert_eq!(talk.refused, Vec::<String>::new());
}

fn returned(talk: &mut Bench<Realtime>) {
    talk.handle(Input::Returned(FunctionResult {
        call: "call-9".into(),
        text: "Jory hid it in the well.".into(),
    }));
}

#[test]
fn a_question_handed_on_is_answered_once_its_result_is_back() {
    for finished_first in [true, false] {
        let mut talk = showing(&greeting());
        asked(&mut talk, "i", "a");
        talk.line(&said("a", "Let me look."));
        talk.line(&called("a", "ask_agent", "{}"));
        if finished_first {
            talk.line(&over("a"));
            assert_eq!(follow_ups(&talk), 0, "nothing to say yet");
        }
        returned(&mut talk);
        if !finished_first {
            assert_eq!(follow_ups(&talk), 0, "it's still talking");
            talk.line(&over("a"));
        }
        assert_eq!(follow_ups(&talk), 1);
        talk.line(&created("b"));
        talk.line(&said("b", "Jory hid it in the well."));
        talk.line(&over("b"));
        assert!(
            matches!(talk.outputs.last(), Some(Output::Answer(whole))
                if whole.last && whole.answer == 1 && whole.text.ends_with("in the well.")),
            "the wait and the result are one answer"
        );
        assert_eq!(talk.refused, Vec::<String>::new());
    }
}

#[test]
fn a_result_that_comes_after_the_reader_moved_on_starts_no_answer() {
    let mut talk = showing(&greeting());
    asked(&mut talk, "i", "a");
    talk.line(&said("a", "Let me look."));
    talk.line(&called("a", "ask_agent", "{}"));
    talk.line(&over("a"));
    talk.line(&started("j"));
    returned(&mut talk);
    assert_eq!(follow_ups(&talk), 0);
    let mut talk = showing(&greeting());
    asked(&mut talk, "i", "a");
    talk.line(&called("a", "ask_agent", "{}"));
    talk.line(&over("a"));
    talk.handle(Input::Interrupt);
    returned(&mut talk);
    assert_eq!(follow_ups(&talk), 0);
}

#[test]
fn the_chat_so_far_goes_in_first_and_is_marked_as_past() {
    let past = |speaker, text: &str| wordperch_harness::EarlierMessage {
        speaker,
        text: text.into(),
    };
    let older = json!({"type": "session.created", "session": {"modalities": ["text", "audio"]}});
    let after = json!({"type": "session.updated", "session": {"modalities": ["text", "audio"], "input_audio_format": "pcm16"}});
    let newer = json!({"type": "session.updated", "session": {"audio": {}}});
    for (greeting, settled, kind) in [(greeting(), newer, "output_text"), (older, after, "text")] {
        let asked = Conversation {
            earlier: vec![
                past(wordperch_harness::Speaker::Reader, "Who has the key?"),
                past(wordperch_harness::Speaker::Agent, "Jory."),
            ],
            ..conversation_defaults()
        };
        let mut talk = greeted(Operation::Conversation(asked), &greeting);
        talk.written.clear();
        talk.line(&settled);
        let items: Vec<_> = talk
            .written
            .iter()
            .map(|line| {
                let at = |at: &str| line.pointer(at).and_then(Value::as_str).unwrap_or_default().to_owned();
                (at("/item/role"), at("/item/content/0/type"), at("/item/content/0/text"))
            })
            .collect();
        let roles: Vec<_> = items.iter().map(|(role, ..)| role.as_str()).collect();
        assert_eq!(roles, ["system", "user", "assistant", "system"]);
        assert_eq!(items.get(1).map(|item| item.2.as_str()), Some("Who has the key?"));
        assert_eq!(items.get(2).map(|item| item.1.as_str()), Some(kind));
        assert!(!kinds(&talk).contains(&"response.create"), "nothing is answered again");
        talk.written.clear();
        talk.line(&settled);
        assert!(talk.written.is_empty(), "the past is given once");
    }
}
