use super::*;

fn label(event: &Value) -> &str {
    data(event)["links"][0]["label"].as_str().unwrap_or_default()
}

fn drawn(stage: &mut Stage, label: &str) {
    assert!(stage.call("show", &web(label)).is_ok());
}

#[test]
fn the_agents_picture_shows_at_once_however_far_ahead_the_words_are() {
    let mut stage = stage();
    stage.sounds(1, 96_000);
    stage.hear(1, "Let me check that in what you've read so far.", false);
    drawn(&mut stage, "hides it from her");
    assert_eq!(cues(&stage.take()), [("agent-web", 1, 0, 0)]);
    stage.hear(2, "They were friends once.", true);
    drawn(&mut stage, "trusts her");
    let shown = stage.take();
    assert_eq!(cues(&shown), [("agent-web", 2, 0, 0), ("agent-web", 2, 0, 0)]);
    assert_eq!(
        [label(&shown[0]), label(&shown[1])],
        ["hides it from her", "trusts her"]
    );
}

#[test]
fn a_picture_leaves_with_the_question_it_was_for() {
    let mut stopped = stage();
    let mut moved_on = stage();
    let mut dropped = stage();
    for stage in [&mut stopped, &mut moved_on, &mut dropped] {
        stage.hear(1, "One moment.", true);
        drawn(stage, "hides it from her");
        stage.take();
    }
    stopped.stopped();
    moved_on.turned();
    dropped.dropped();
    for stage in [&mut stopped, &mut moved_on, &mut dropped] {
        stage.hear(2, "He keeps it.", true);
        assert_eq!(cues(&stage.take()), []);
    }
}

#[test]
fn a_false_start_keeps_what_was_drawn_and_what_is_drawn_during_it() {
    let mut stage = stage();
    stage.hear(1, "One moment.", true);
    drawn(&mut stage, "hides it from her");
    stage.paused();
    assert_eq!(cues(&stage.take()), []);
    stage.hear(2, "As I said.", false);
    assert_eq!(label(&stage.take()[0]), "hides it from her");
    stage.paused();
    drawn(&mut stage, "trusts her");
    assert_eq!(cues(&stage.take()), [], "nobody is answering");
    stage.hear(3, "As I said.", false);
    let shown = stage.take();
    assert_eq!(
        (cues(&shown), label(&shown[0])),
        (vec![("agent-web", 3, 0, 0)], "trusts her")
    );
}

#[test]
fn an_older_picture_never_comes_back_over_a_newer_one() {
    let mut stage = stage();
    stage.hear(1, "One moment.", true);
    drawn(&mut stage, "hides it from her");
    stage.turned();
    stage.take();
    assert!(stage.call("show", &lamps()).is_ok());
    stage.hear(2, "It grows.", true);
    assert_eq!(cues(&stage.take()), [("agent-lamps", 2, 0, 0)]);
    stage.hear(3, "And it goes on.", true);
    assert_eq!(cues(&stage.take()), [("agent-lamps", 3, 0, 0)]);
}

#[test]
fn a_change_can_make_it_another_kind_of_picture() {
    let mut stage = stage();
    stage.hear(1, "Look.", true);
    drawn(&mut stage, "hides it from her");
    stage.take();
    let bare = json!({"picture": "web", "kind": "passage"});
    assert_eq!(
        stage.call("change", &bare.to_string()).map_err(|unmet| unmet.reason),
        Err("invalid_picture"),
        "a passage needs its quote"
    );
    let quote = json!({"picture": "web", "kind": "passage", "quote": "Jory keeps the key to the lighthouse"});
    assert_eq!(stage.call("change", &quote.to_string()), Ok("It's shown.".to_owned()));
    let shown = stage.take();
    assert_eq!(cues(&shown), [("agent-web", 1, 0, 0)]);
    let root = &shown[0]["messages"][0]["createSurface"]["components"][0]["component"];
    assert_eq!((root, &shown[0]["source"]), (&json!("Passage"), &json!("quoted")));
    let unread = json!({"picture": "web", "kind": "edge", "names": ["Corin"]});
    assert_eq!(
        stage.call("change", &unread.to_string()).map_err(|unmet| unmet.reason),
        Err("past_the_readers_place")
    );
}
