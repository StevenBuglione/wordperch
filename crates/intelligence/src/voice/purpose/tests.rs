use super::*;
use crate::voice::{Doing, asks, instructions, work};

const WAYS: [Way; 5] = [Way::Agent, Way::Tool, Way::Helper, Way::Action, Way::None];

const fn first(way: Way) -> Manner {
    Manner {
        way,
        first: true,
        interrupts: true,
    }
}

fn every_voice() -> Vec<String> {
    let some = ["continue".to_owned()];
    vec![
        instructions(&[], true, "en"),
        instructions(&[], false, "en"),
        instructions(&some, false, "en"),
        asks(&[], "en"),
        asks(&some, "en"),
        work(Doing::default(), "en", None, None),
    ]
}

#[test]
fn every_voice_is_told_to_speak_first_and_none_to_stay_quiet() {
    for said in every_voice() {
        for way in WAYS {
            let recap = told(&said, Purpose::CatchUp, first(way));
            assert!(!recap.contains(QUIET), "{recap}");
            assert!(recap.contains("You speak first and at once") && recap.contains("20 to 30 seconds"));
            let remembers = told(&said, Purpose::Remember, first(way));
            assert!(remembers.contains("ask in one short sentence what they remember"));
            assert!(remembers.contains("Then listen") && remembers.contains("at most two things"));
            for one in [recap, remembers] {
                assert!(
                    one.contains("go back to the story in a new sentence, without starting over")
                        && one.contains("Never say or hint")
                );
                assert!(one.contains("Ask it once"));
            }
        }
    }
}

#[test]
fn a_voice_that_cannot_begin_waits_for_the_readers_words() {
    let waits = Manner {
        first: false,
        ..first(Way::Tool)
    };
    let recap = told("", Purpose::CatchUp, waits);
    assert!(recap.contains("say “catch me up”") && recap.contains("The reader speaks first"));
    assert!(recap.contains("20 to 30 seconds") && !recap.contains("You speak first"));
    let remembers = told("", Purpose::Remember, waits);
    assert!(remembers.contains("The reader speaks first") && remembers.contains("at most two things"));
    assert!(!remembers.contains("You speak first"));
}

#[test]
fn a_voice_that_cannot_be_interrupted_keeps_it_shorter() {
    let recap = told(
        "",
        Purpose::CatchUp,
        Manner {
            interrupts: false,
            ..first(Way::Agent)
        },
    );
    assert!(recap.contains("about 15 seconds") && !recap.contains("20 to 30"));
}

#[test]
fn each_way_of_ending_is_named_only_to_a_voice_that_has_it() {
    let tool = told("", Purpose::CatchUp, first(Way::Tool));
    assert!(tool.contains("go_on_reading") && tool.contains("end_conversation"));
    for way in [Way::Agent, Way::Helper, Way::Action, Way::None] {
        let other = told("", Purpose::CatchUp, first(way));
        assert!(
            !other.contains("go_on_reading") && !other.contains("end_conversation"),
            "{way:?}"
        );
    }
}

#[test]
fn an_agent_is_told_what_was_heard_without_the_rest() {
    assert!(heard_to("rang the bell").contains("“rang the bell”"));
    assert!(heard_to("").contains("before they heard any of it"));
}

#[test]
fn the_opening_names_the_apps_language() {
    assert_eq!(
        opening(Purpose::CatchUp, "es-MX"),
        "The reader tapped “Catch me up”. Give them the recap now. Speak Spanish."
    );
    assert!(opening(Purpose::Remember, "").ends_with("what they remember."));
}

#[test]
fn a_yes_in_the_readers_own_words_goes_on_reading() {
    for line in [
        "Yes.",
        "Yes, let's go on.",
        "Sure, go ahead",
        "Keep reading",
        "Yeah, back to the book please",
        "Let's keep going",
        "Read to me",
        "Sí, sigamos.",
        "Vale, a leer",
        "Continúa leyendo",
    ] {
        assert_eq!(agrees(line), Some(true), "{line}");
    }
}

#[test]
fn a_no_a_question_or_a_condition_does_not() {
    for line in ["No thanks", "Stop", "No, gracias"] {
        assert_eq!(agrees(line), Some(false), "{line}");
    }
    for line in [
        "Yes, but who is Jory?",
        "Wait, who had the key",
        "Not yet",
        "Sure, what about the boat",
        "Mara lied to him",
        "Sí, pero antes dime quién es",
        "",
    ] {
        assert_eq!(agrees(line), None, "{line}");
    }
}
