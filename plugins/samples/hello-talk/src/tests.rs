use serde_json::json;
use wordperch_harness::bench::Bench;
use wordperch_harness::rehearsal::declared;
use wordperch_harness::{Conversation, Input, Operation, Output, Tools, VoiceSpec};

use crate::HelloTalk;
use crate::service::TalkServer;

fn spec() -> VoiceSpec {
    declared(include_str!("../plugin.json"))
}

wordperch_harness::voice_agent_contract!(HelloTalk, TalkServer, include_str!("../plugin.json"));

#[test]
fn stopping_an_answer_tells_the_server_and_drops_what_was_on_its_way() {
    let talk = Operation::Conversation(Conversation {
        instructions: "Answer from the passage.".into(),
        context: "Jory keeps the key.".into(),
        language: "en".into(),
        model: None,
        voice: Some("bass".into()),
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
    });
    let mut bench = Bench::<HelloTalk>::with(spec().protocol, String::new(), talk);
    assert_eq!(
        bench.written.first().and_then(|line| line.pointer("/hello/voice")),
        Some(&json!("bass"))
    );
    bench.line(&json!({"is": "ready"}));
    let sound = |answer: u32| json!({"is": "sound", "answer": answer, "data": "AQA="});
    bench.line(&sound(1));
    bench.handle(Input::Interrupt);
    bench.handle(Input::Interrupt);
    assert_eq!(bench.written.get(1..), Some([json!({"hush": 1})].as_slice()));
    bench.line(&sound(1));
    bench.line(&sound(2));
    let answers = bench.outputs.iter().filter_map(|output| {
        if let Output::Audio(sound) = output {
            Some(sound.answer)
        } else {
            None
        }
    });
    assert_eq!(answers.collect::<Vec<_>>(), [1, 2]);
    assert_eq!(bench.refused, Vec::<String>::new());
}
