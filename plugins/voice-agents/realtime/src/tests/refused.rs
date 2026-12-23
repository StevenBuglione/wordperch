use super::*;

fn refuse(talk: &mut Bench<Realtime>) {
    talk.handle(Input::Returned(FunctionResult {
        call: "call-9".into(),
        text: "Ask it aloud.".into(),
    }));
}

#[test]
fn a_refused_question_is_said_in_the_same_answer_while_it_goes_on() {
    let mut talk = showing(&greeting());
    asked(&mut talk, "i", "a");
    talk.line(&said("a", "He keeps it."));
    talk.line(&called("a", "show", "{}"));
    refuse(&mut talk);
    assert_eq!(
        talk.written.last().map(|line| &line["item"]["content"][0]["text"]),
        Some(&json!("Ask it aloud."))
    );
    assert_eq!(follow_ups(&talk), 0, "not while the answer goes on");
    talk.line(&over("a"));
    assert_eq!(follow_ups(&talk), 1);
    talk.line(&created("b"));
    talk.line(&said("b", " Who has it?"));
    talk.line(&over("b"));
    assert_eq!(follow_ups(&talk), 1);
    assert!(matches!(talk.outputs.last(), Some(Output::Answer(whole)) if whole.last && whole.answer == 1));
}

#[test]
fn a_question_refused_after_the_answer_is_said_in_a_new_one_and_never_for_ever() {
    let mut talk = showing(&greeting());
    asked(&mut talk, "i", "a");
    for (response, next) in [("a", 1), ("b", 2), ("c", 2)] {
        talk.line(&created(response));
        talk.line(&said(response, "He keeps it."));
        talk.line(&called(response, "show", "{}"));
        talk.line(&over(response));
        refuse(&mut talk);
        assert_eq!(follow_ups(&talk), next, "{response}");
    }
}

#[test]
fn a_question_refused_as_the_reader_speaks_or_stops_isnt_said() {
    let mut talk = showing(&greeting());
    asked(&mut talk, "i", "a");
    talk.line(&said("a", "He keeps it."));
    talk.line(&called("a", "show", "{}"));
    talk.line(&over("a"));
    talk.line(&started("j"));
    refuse(&mut talk);
    assert_eq!(follow_ups(&talk), 0, "the reader has the floor");
    let mut talk = showing(&greeting());
    asked(&mut talk, "i", "a");
    talk.line(&called("a", "show", "{}"));
    talk.handle(Input::Interrupt);
    refuse(&mut talk);
    assert_eq!(follow_ups(&talk), 0, "they stopped the voice");
}

#[test]
fn a_warning_about_what_is_ahead_never_makes_the_voice_speak() {
    let warn = |talk: &mut Bench<Realtime>| talk.handle(Input::Noticed("Don't hint at it.".into()));
    let mut talk = showing(&greeting());
    asked(&mut talk, "i", "a");
    talk.line(&said("a", "He keeps it."));
    talk.line(&called("a", "show", "{}"));
    warn(&mut talk);
    talk.line(&over("a"));
    warn(&mut talk);
    assert_eq!(follow_ups(&talk), 0, "it had already said something");
    let mut talk = showing(&greeting());
    asked(&mut talk, "i", "a");
    talk.line(&called("a", "show", "{}"));
    warn(&mut talk);
    talk.line(&over("a"));
    assert_eq!(follow_ups(&talk), 1, "an answer without a word still gets its words");
}
