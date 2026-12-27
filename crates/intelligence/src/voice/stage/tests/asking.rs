use super::*;

fn asks(words: &str, text: &str) -> String {
    json!({"picture": "key", "text": text, "choices": ["Mara", "Jory"], "words": words}).to_string()
}

#[test]
fn a_question_in_any_language_is_shown() {
    for text in [
        "¿Cuántas llaves hay?",
        "Wie viele?",
        "Кто его взял?",
        "Whose key is it?",
    ] {
        let mut stage = stage();
        stage.called(1, ("c", "show"), &held("keeps the key"));
        stage.called(1, ("d", "ask"), &asks("now tell me", text));
        stage.hear(1, "He keeps the key. Now tell me.", true);
        assert_eq!(data(&stage.take()[1])["ask"]["text"], text);
        assert_eq!(stage.refused(), [], "{text}");
    }
}

fn told(stage: &mut Stage) -> Vec<(String, bool)> {
    let refused = stage.refused().into_iter();
    refused.map(|one| (one.call, one.asks)).collect()
}

fn with_the_key() -> Stage {
    let mut stage = stage();
    stage.called(1, ("c", "show"), &held("keeps the key"));
    stage.hear(1, "He keeps the key.", false);
    assert_eq!(stage.refused(), []);
    stage
}

#[test]
fn a_question_refused_for_a_harmless_reason_is_asked_aloud() {
    let mut stage = with_the_key();
    stage.called(1, ("d", "ask"), &asks("words nobody says", "Who has it?"));
    stage.called(1, ("e", "ask"), &asks("", ""));
    assert_eq!(told(&mut stage), []);
    stage.hear(1, "He keeps the key. That's all.", true);
    let refused = stage.refused();
    assert!(
        refused[0].asks && refused[0].words.contains("Ask it aloud"),
        "{refused:?}"
    );
    assert_eq!((refused.len(), stage.refused().len()), (1, 0), "once");
    let crowded = json!({"picture": "key", "text": "Who has it?", "choices": ["a", "b", "c", "d", "e", "f"]});
    let gone = json!({"picture": "gone", "text": "Who has it?"});
    let odd = json!({"picture": "key", "text": "Who has it?", "choices": "a drowned keeper"});
    for wrong in [crowded, gone, odd] {
        let mut stage = with_the_key();
        stage.called(1, ("d", "ask"), &wrong.to_string());
        let refused = stage.refused();
        assert!(refused.len() == 1 && refused[0].asks, "{wrong}: {refused:?}");
        assert!(!refused[0].words.contains("drowned"), "{refused:?}");
    }
}

#[test]
fn what_goes_past_the_readers_place_is_never_offered_aloud_or_repeated() {
    let name = asks("now tell me", "¿Quién ahogó a Corin?");
    let choice = json!({"picture": "key", "text": "Who has it?", "choices": ["Mara", "Corin"]});
    let crowded = json!({"picture": "key", "text": "Corin?", "choices": ["a", "b", "c", "d", "e", "f"]});
    let gone = json!({"picture": "gone", "text": "Did Corin do it?"});
    let quote = json!({"picture": "p", "kind": "passage", "quote": "drowned the lighthouse keeper at Thornmouth"});
    let edge = json!({"picture": "p", "kind": "edge", "names": ["Corin"]});
    let odd = json!({"picture": "p", "kind": "passage", "quote": ["drowned the lighthouse keeper"]});
    let calls = [
        ("ask", name),
        ("ask", choice.to_string()),
        ("ask", crowded.to_string()),
        ("ask", gone.to_string()),
        ("ask", "Did Corin do it?".to_owned()),
        ("show", web("is Corin’s son")),
        ("show", quote.to_string()),
        ("show", edge.to_string()),
        ("show", odd.to_string()),
    ];
    for (tool, call) in calls {
        let mut stage = with_the_key();
        stage.called(1, ("d", tool), &call);
        let refused = stage.refused();
        assert!(refused.len() == 1 && !refused[0].asks, "{call}: {refused:?}");
        let words = &refused[0].words;
        assert!(
            words.contains("don't hint at it") && !words.contains("aloud"),
            "{call}: {words}"
        );
        for unread in ["Corin", "Thornmouth", "drowned", "keeper", "ahogó"] {
            assert!(!words.contains(unread), "{call}: {words}");
        }
    }
}

#[test]
fn a_held_question_is_still_checked_when_its_words_never_come() {
    let mut stage = stage();
    stage.called(1, ("c", "show"), &held("words nobody says"));
    stage.called(1, ("d", "ask"), &asks("nor these", "Did Corin take it?"));
    stage.hear(1, "He keeps it.", true);
    let refused = stage.refused();
    let asked = refused.iter().find(|one| one.call == "d");
    let quiet = asked.is_some_and(|one| !one.asks && !one.words.contains("Corin") && !one.words.contains("aloud"));
    assert!(quiet && refused.len() == 2, "{refused:?}");
}

#[test]
fn a_noun_that_may_be_a_name_is_taken_for_one() {
    let mut stage = with_the_key();
    stage.called(1, ("d", "ask"), &asks("", "Wer nahm den Leuchter?"));
    let refused = stage.refused();
    assert!(
        !refused[0].asks && !refused[0].words.contains("Leuchter"),
        "{refused:?}"
    );
}

#[test]
fn an_answer_that_was_stopped_has_nothing_refused() {
    let mut stage = stage();
    stage.called(1, ("c", "show"), &held("keeps the key"));
    stage.stopped();
    stage.hear(1, "He", true);
    assert_eq!(stage.refused(), []);
}
