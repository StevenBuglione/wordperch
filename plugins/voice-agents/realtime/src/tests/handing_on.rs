use super::*;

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
    let after =
        json!({"type": "session.updated", "session": {"modalities": ["text", "audio"], "input_audio_format": "pcm16"}});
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
