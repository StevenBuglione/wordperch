use std::collections::BTreeMap;

use super::book::tests::{book, unnumbered};
use super::*;

mod eager;
mod shared;
mod staying;
mod writing;

const LARGEST_EVENT: usize = 32 * 1_024;

fn stage() -> Stage {
    Stage::new(Some(book()))
}

fn web(label: &str) -> String {
    json!({"picture": "Web", "kind": "ties", "focus": "Jory", "nodes": [{"name": "Jory"}, {"name": "Mara"}],
        "links": [{"from": "Jory", "to": "Mara", "label": label}]})
    .to_string()
}

fn lamps() -> String {
    json!({"picture": "lamps", "kind": "count", "summary": "The lamps double each year.", "one": "lamp",
        "many": "lamps", "start": 2, "every": 1, "unit": "years", "end": 10,
        "control": {"label": "new lamps", "value": 2, "min": 0, "max": 6, "step": 1}})
    .to_string()
}

fn data(event: &Value) -> &Value {
    &event["messages"][0]["createSurface"]["dataModel"]
}

fn cues(events: &[Value]) -> Vec<(&str, u64, u64, u64)> {
    let number = |event: &Value, key: &str| event[key].as_u64().unwrap_or(u64::MAX);
    events
        .iter()
        .map(|event| {
            let surface = event["surface"].as_str().unwrap_or_default();
            (
                surface,
                number(event, "answer"),
                number(event, "at"),
                number(event, "sound"),
            )
        })
        .collect()
}

fn touch(surface: &str, thing: &str, value: impl Into<Value>, words: &str) -> Map<String, Value> {
    let touch = json!({"surface": surface, "thing": thing, "value": value.into(), "words": words});
    touch.as_object().cloned().unwrap_or_default()
}

fn held(words: &str) -> String {
    json!({"picture": "key", "kind": "passage", "quote": "Jory keeps the key to the lighthouse", "words": words})
        .to_string()
}

#[test]
fn what_the_book_knows_comes_first_and_the_agents_picture_grows_out_of_it() {
    let mut stage = stage();
    stage.hear(1, "Let me look at Jory.", true);
    let known = stage.take();
    assert_eq!(cues(&known), [("known-1", 1, 15, 0)]);
    assert_eq!(known[0]["source"], "known");
    assert_eq!(data(&known[0])["people"][0]["name"], "Jory");
    assert_eq!(
        stage.call("show", &web("hides the key from her")),
        Ok("It's shown.".to_owned())
    );
    let drawn = stage.take();
    assert_eq!(cues(&drawn), [("agent-web", 1, 15, 0)], "right behind the last one");
    assert_eq!(
        (&drawn[0]["from"], &drawn[0]["source"]),
        (&json!("Jory"), &json!("reading"))
    );
    stage.hear(2, "Jory and Mara again.", true);
    assert_eq!(
        cues(&stage.take()),
        [("agent-web", 2, 0, 0)],
        "the agent's picture stays"
    );
    stage.turned();
    stage.hear(3, "Jory and Mara again.", true);
    assert_eq!(stage.take().len(), 2, "until the reader speaks again");
}

#[test]
fn a_second_name_changes_the_same_edge() {
    let mut stage = stage();
    stage.hear(1, "Jory knows Mara.", true);
    let shown = stage.take();
    assert_eq!(cues(&shown), [("known-1", 1, 0, 0), ("known-1", 1, 11, 0)]);
    assert_eq!(data(&shown[1])["people"].as_array().map(Vec::len), Some(2));
}

#[test]
fn a_book_whose_chapters_have_no_numbers_never_shows_one() {
    let mut stage = Stage::new(Some(unnumbered()));
    let edge = json!({"picture": "p", "kind": "edge", "names": ["Jory"]}).to_string();
    assert!(stage.call("show", &edge).is_err());
    stage.hear(1, "Jory knows Mara.", true);
    let shown = stage.take();
    assert!(!shown.is_empty(), "the passage stands in for the edge");
    for one in &shown {
        let data = data(one);
        assert!(data["quote"].is_string() && data.get("chapters").is_none(), "{data}");
        assert!(!data["where"].to_string().contains("Chapter"), "{data}");
    }
}

#[test]
fn a_transcript_that_is_late_or_in_pieces_shows_the_same() {
    let whole = "Jory keeps it. As it says, the tide was loud at Saltmere, and Jory never looked back.";
    let mut at_once = stage();
    at_once.hear(1, whole, true);
    let mut pieces = stage();
    for piece in whole.split_inclusive(' ') {
        pieces.hear(1, piece, false);
    }
    pieces.hear(1, whole, true);
    let shown = at_once.take();
    assert_eq!(cues(&shown), cues(&pieces.take()));
    assert_eq!(shown.len(), 2);
    assert_eq!(shown[1]["source"], "quoted");
    assert_eq!(shown[1]["place"]["href"], "c2.xhtml");
}

#[test]
fn a_picture_drawn_while_nobody_speaks_waits_for_the_next_answer() {
    let mut stage = stage();
    stage.turned();
    assert!(stage.call("show", &web("hides it from her")).is_ok());
    assert!(stage.call("show", &web("trusts her")).is_ok());
    assert_eq!(stage.take(), Vec::<Value>::new());
    stage.hear(1, "He ", false);
    let shown = stage.take();
    assert_eq!(cues(&shown), [("agent-web", 1, 0, 0)]);
    assert_eq!(data(&shown[0])["links"][0]["label"], "trusts her", "only the newest");
}

#[test]
fn stopping_drops_what_nobody_has_seen() {
    let mut stage = stage();
    stage.turned();
    assert!(stage.call("show", &web("hides it from her")).is_ok());
    stage.stopped();
    stage.hear(1, "He keeps it.", true);
    assert_eq!(stage.take(), Vec::<Value>::new());
    stage.hear(2, "Jory", false);
    stage.called(2, ("c", "show"), &held("keeps the key"));
    stage.stopped();
    stage.hear(2, " keeps the key.", true);
    assert_eq!(stage.take(), Vec::<Value>::new(), "a stopped answer shows nothing more");
}

#[test]
fn a_voices_own_picture_takes_the_moment_of_its_word_and_never_shows_without_it() {
    let mut stage = stage();
    stage.called(1, ("c", "show"), &held("keeps the key"));
    stage.sounds(1, 48_000);
    stage.hear(1, "Well, he keeps the", false);
    assert_eq!(stage.take(), Vec::<Value>::new());
    stage.sounds(1, 48_000);
    stage.hear(1, " key close.", false);
    let shown = stage.take();
    assert_eq!(cues(&shown), [("agent-key", 1, 9, 1_000)]);
    stage.called(2, ("c", "show"), &held("forgets the key"));
    stage.hear(2, "He lost it.", true);
    stage.hear(3, "He forgets the key.", true);
    let later = stage.take();
    assert_eq!(cues(&later), [("agent-key", 2, 0, 0), ("agent-key", 3, 0, 0)]);
    for again in later {
        assert_eq!(
            again["messages"], shown[0]["messages"],
            "words never said, and not in the next answer"
        );
    }
}

#[test]
fn the_readers_value_stays_in_every_later_picture() {
    let mut stage = stage();
    stage.hear(1, "It grows.", true);
    assert!(stage.call("show", &lamps()).is_ok());
    let moved = stage.touched(&touch("agent-lamps", "control", 5, "What if it's 5?"));
    assert_eq!(moved, Some(Touched::Moved("The reader set “new lamps” to 5.".into())));
    stage.take();
    let control = json!({"label": "new lamps", "value": 1, "min": 0, "max": 6, "step": 1});
    let calls = [
        ("change", json!({"picture": "lamps", "time": 4})),
        ("change", json!({"picture": "lamps", "control": control})),
        (
            "ask",
            json!({"picture": "lamps", "text": "how many by then?", "choices": ["ten", "a thousand"]}),
        ),
        ("ask", json!({"picture": "lamps", "text": ""})),
    ];
    for (tool, call) in calls {
        let told = stage.call(tool, &call.to_string());
        assert!(
            told.is_ok_and(|told| told.contains("to 5, and that stays")),
            "the agent is told"
        );
        let shown = stage.take();
        assert_eq!(data(&shown[0])["control"]["value"].as_f64(), Some(5.0), "{tool}");
    }
    assert!(stage.call("show", &lamps()).is_ok());
    assert_eq!(
        data(&stage.take()[0])["control"]["value"].as_f64(),
        Some(5.0),
        "even drawn anew"
    );
    let far = stage.touched(&touch("agent-lamps", "control", 900, ""));
    assert_eq!(far, Some(Touched::Moved("The reader set “new lamps” to 6.".into())));
    assert_eq!(stage.touched(&touch("agent-lamps", "control", "lots", "")), None);
}

#[test]
fn a_question_leaves_once_the_reader_answers() {
    let mut stage = stage();
    stage.hear(1, "Guess.", true);
    assert!(stage.call("show", &lamps()).is_ok());
    let ask = json!({"picture": "lamps", "text": "how many?", "choices": ["ten", "a thousand"]});
    assert!(stage.call("ask", &ask.to_string()).is_ok());
    assert_eq!(data(&stage.take()[1])["ask"]["choices"][0]["text"], "Ten");
    stage.turned();
    stage.hear(2, "Right.", true);
    let shown = stage.take();
    assert_eq!(cues(&shown), [("agent-lamps", 2, 0, 0)]);
    assert_eq!(data(&shown[0]).get("ask"), None);
}

#[test]
fn pointing_lights_one_thing_in_the_same_picture() {
    let mut stage = stage();
    stage.hear(1, "Look.", true);
    assert!(stage.call("show", &web("hides it from her")).is_ok());
    assert!(stage.call("point", r#"{"picture": "web", "at": "Mara"}"#).is_ok());
    let shown = stage.take();
    assert_eq!(cues(&shown), [("agent-web", 1, 0, 0), ("agent-web", 1, 0, 0)]);
    assert_eq!(data(&shown[1])["focus"], "Mara");
    assert_eq!(data(&shown[1])["links"], data(&shown[0])["links"]);
}

#[test]
fn what_a_picture_cant_say_is_refused_and_shows_nothing() {
    let mut stage = stage();
    stage.hear(1, "Look.", true);
    let calls = [
        ("change", web("x"), "no_such_picture"),
        ("show", web("is Corin’s son"), "past_the_readers_place"),
        ("show", "[]".to_owned(), "invalid_picture"),
        ("show", "x".repeat(20_000), "invalid_picture"),
        ("erase", web("x"), "unknown_tool"),
    ];
    for (tool, call, reason) in calls {
        assert_eq!(stage.call(tool, &call).map_err(|unmet| unmet.reason), Err(reason));
    }
    assert_eq!(stage.take(), Vec::<Value>::new());
    let mut without = Stage::new(None);
    without.hear(1, "Jory keeps it.", true);
    assert_eq!(
        without.call("show", &web("x")).map_err(|unmet| unmet.reason),
        Err("no_book")
    );
    assert_eq!(without.take(), Vec::<Value>::new());
}

fn every_place_for(words: &str) -> Vec<Value> {
    let nodes = json!([{"name": "Jory"}, {"name": "Mara"}]);
    let links = json!([{"from": "Jory", "to": "Mara"}]);
    let ties = |change: Value| merged(&json!({"kind": "ties", "nodes": nodes, "links": links}), &change);
    let edge = |change: Value| merged(&json!({"kind": "edge", "names": ["Jory"]}), &change);
    let spots = json!([{"name": "the stair", "x": 20, "y": 30}]);
    let place = |change: Value| {
        merged(
            &json!({"kind": "place", "summary": "The stair.", "places": spots}),
            &change,
        )
    };
    let lamps: Value = serde_json::from_str(&lamps()).unwrap_or_default();
    let count = |change: Value| merged(&lamps, &change);
    let quoted = json!({"kind": "passage", "quote": "Jory keeps the key to the lighthouse"});
    let labelled = json!({"label": words, "value": 2, "min": 0, "max": 6, "step": 1});
    vec![
        json!({"kind": "passage", "quote": words}),
        merged(&quoted, &json!({"echo": words})),
        edge(json!({"names": [words]})),
        edge(json!({"names": ["Jory", words]})),
        edge(json!({"quotes": [words]})),
        edge(json!({"title": words})),
        ties(json!({"title": words})),
        ties(json!({"nodes": [{"name": "Jory"}, {"name": "Mara"}, {"name": words}]})),
        ties(json!({"nodes": [{"name": "Jory"}, {"name": "Mara", "detail": words}]})),
        ties(json!({"nodes": [{"name": "Jory"}, {"name": "Mara"}, {"name": words, "hidden": true}]})),
        ties(json!({"links": [{"from": "Jory", "to": "Mara", "label": words}]})),
        ties(json!({"links": [{"from": "Jory", "to": "Mara", "label": words, "imagined": true}]})),
        ties(json!({"links": [{"from": "Jory", "to": "Mara", "quote": words}]})),
        place(json!({"summary": words})),
        place(json!({"quote": words})),
        place(json!({"places": [{"name": words, "x": 20, "y": 30}]})),
        place(json!({"people": [{"name": words, "at": "the stair"}]})),
        count(json!({"summary": words})),
        count(json!({"quote": words})),
        count(json!({"one": words})),
        count(json!({"many": words})),
        count(json!({"unit": words})),
        count(json!({"control": labelled})),
        ties(json!({"question": {"text": words, "choices": ["yes", "no"]}})),
        ties(json!({"question": {"text": "who has it?", "choices": ["nobody", words]}})),
    ]
}

fn merged(whole: &Value, change: &Value) -> Value {
    let mut whole = whole.as_object().cloned().unwrap_or_default();
    whole.extend(change.as_object().cloned().unwrap_or_default());
    Value::Object(whole)
}

#[test]
fn nothing_past_the_readers_place_leaves_in_any_part_of_any_picture() {
    const UNREAD: &str = "Corin drowned the lighthouse keeper at Thornmouth";
    let mut stage = stage();
    stage.hear(1, "Look.", true);
    assert!(stage.call("show", &web("hides it from her")).is_ok());
    stage.take();
    for (at, asked) in every_place_for(UNREAD).into_iter().enumerate() {
        let new = merged(&asked, &json!({"picture": format!("new {at}")}));
        for (tool, call) in [("show", new), ("show", merged(&asked, &json!({"picture": "web"})))] {
            let told = stage.call(tool, &call.to_string()).map_err(|unmet| unmet.reason);
            assert!(
                matches!(told, Err("past_the_readers_place" | "quote_not_found")),
                "{call} was {told:?}"
            );
        }
    }
    let asks = json!({"picture": "web", "text": UNREAD, "choices": ["yes", "no"]});
    let titled = json!({"picture": "web", "title": UNREAD});
    for (tool, call) in [("ask", asks), ("change", titled)] {
        assert!(stage.call(tool, &call.to_string()).is_err(), "{tool}");
    }
    drop(stage.call("point", &json!({"picture": "web", "at": UNREAD}).to_string()));
    stage.hear(2, UNREAD, true);
    stage.look(Some(2));
    let left = Value::from(stage.take()).to_string();
    for word in ["Corin", "Thornmouth", "drowned"] {
        assert!(!left.contains(word), "{word} left in {left}");
    }
}

#[test]
fn the_same_pictures_are_drawn_once_their_words_have_been_read() {
    for (at, asked) in every_place_for("Mara asked him twice").into_iter().enumerate() {
        let mut stage = stage();
        stage.hear(1, "Look.", true);
        let call = merged(&asked, &json!({"picture": format!("new {at}")}));
        let told = stage.call("show", &call.to_string()).map_err(|unmet| unmet.reason);
        let named = asked["kind"] == "edge" && asked["names"].to_string().contains("twice");
        assert_eq!(told.is_ok(), !named, "{call} was {told:?}");
    }
}

#[test]
fn a_touch_is_the_readers_words_on_a_picture_that_is_there() {
    let mut stage = stage();
    stage.hear(1, "Jory.", true);
    let words = "Who is Jory?";
    let asked = |surface: &str, words: &str| touch(surface, "Jory", Value::Null, words);
    assert_eq!(
        stage.touched(&asked("known-1", words)),
        Some(Touched::Asked(words.into()))
    );
    assert_eq!(stage.touched(&asked("known-7", words)), None);
    assert_eq!(stage.touched(&asked("known-1", &"a".repeat(201))), None);
    assert_eq!(stage.touched(&asked("known-1", "see https://elsewhere.example")), None);
}

#[test]
fn the_search_is_told_on_the_picture_that_is_up() {
    let mut stage = stage();
    stage.hear(1, "Jory. Let me look.", true);
    stage.take();
    stage.look(Some(2));
    stage.look(None);
    stage.look(None);
    let told = stage.take();
    let looking: Vec<_> = told
        .iter()
        .map(|event| (&event["surface"], &event["looking"]))
        .collect();
    assert_eq!(
        looking,
        [
            (&json!("known-1"), &json!({"chapter": 2})),
            (&json!("known-1"), &Value::Null)
        ]
    );
}

fn played() -> Vec<Value> {
    let mut stage = stage();
    let mut played = Vec::new();
    stage.hear(1, "Jory. Mara found the key beside the river.", true);
    assert!(stage.call("show", &web("hides it from her")).is_ok());
    assert!(stage.call("point", r#"{"picture": "web", "at": "Mara"}"#).is_ok());
    played.extend(stage.take());
    stage.turned();
    stage.hear(2, "It grows.", true);
    assert!(stage.call("show", &lamps()).is_ok());
    stage.touched(&touch("agent-lamps", "control", 4, ""));
    assert!(stage.call("change", r#"{"picture": "lamps", "time": 4}"#).is_ok());
    assert!(
        stage
            .call("change", r#"{"picture": "web", "title": "the key"}"#)
            .is_ok()
    );
    played.extend(stage.take());
    played
}

#[test]
fn an_app_that_missed_the_beginning_ends_with_the_same_stage() {
    fn seen(events: &[Value]) -> (BTreeMap<String, Value>, String) {
        let mut surfaces = BTreeMap::new();
        let mut up = String::new();
        for event in events {
            up = event["surface"].as_str().unwrap_or_default().to_owned();
            surfaces.insert(up.clone(), event["messages"].clone());
        }
        (surfaces, up)
    }
    let events = played();
    assert!(events.len() >= 7);
    let (whole, last) = seen(&events);
    for missed in 0..events.len() {
        let (surfaces, up) = seen(&events[missed..]);
        assert_eq!(up, last);
        for (name, picture) in &surfaces {
            assert_eq!(whole.get(name), Some(picture), "{name} after missing {missed}");
        }
    }
}

#[test]
fn a_whole_picture_stays_small() {
    let many = |count: usize, one: &dyn Fn(usize) -> Value| (0..count).map(one).collect::<Vec<_>>();
    let name = |at: usize| format!("{at} {}", "a".repeat(70));
    let nodes = many(12, &|at| json!({"name": name(at), "detail": "a".repeat(160)}));
    let links = many(
        16,
        &|at| json!({"from": name(at % 12), "to": name((at + 1) % 12), "label": "a".repeat(80)}),
    );
    let path = many(24, &|at| json!([at, at]));
    let largest = [
        json!({"picture": "a", "kind": "ties", "nodes": nodes, "links": links}),
        json!({"picture": "b", "kind": "place", "summary": "a".repeat(400),
            "places": many(12, &|at| json!({"name": name(at), "x": 1, "y": 1})),
            "people": many(12, &|at| json!({"name": name(at), "at": name(at)})),
            "ways": many(10, &|_| json!({"path": path})), "waters": many(4, &|_| json!({"path": path, "width": 9}))}),
    ];
    let mut stage = stage();
    stage.hear(1, "Look.", true);
    for picture in largest {
        assert_eq!(
            stage.call("show", &picture.to_string()).map_err(|unmet| unmet.words),
            Ok("It's shown.".into())
        );
    }
    let shown: Vec<Value> = stage.take().into_iter().chain(played()).collect();
    for event in shown {
        assert!(event.to_string().len() <= LARGEST_EVENT);
        assert!(event["plain"].as_str().is_some_and(|plain| !plain.is_empty()));
    }
}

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
