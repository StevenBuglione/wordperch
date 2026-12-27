use std::collections::BTreeSet;

use super::super::book::tests::{book, with};
use super::super::cards::{self, EVERY};
use super::super::check::Shape;
use super::*;

fn drawn(asked: Value) -> Result<Picture, &'static str> {
    draw(&book(), &fields(asked), None).map_err(|unmet| unmet.reason)
}

fn count() -> Value {
    json!({"kind": "count", "summary": "the lamps double each year", "one": "lamp", "many": "lamps", "start": 2,
        "every": 1, "unit": "years", "end": 10, "control": {"label": "new lamps", "value": 2, "min": 0, "max": 6, "step": 1}})
}

#[test]
fn a_count_runs_to_its_end_unless_the_reader_is_still_guessing() {
    let at = |change: Value| {
        let mut asked = fields(count());
        asked.extend(fields(change));
        drawn(Value::Object(asked)).map(|picture| picture.data["time"].as_f64())
    };
    assert_eq!(at(json!({})), Ok(Some(10.0)));
    assert_eq!(at(json!({"time": 4})), Ok(Some(4.0)));
    assert_eq!(at(json!({"time": 0})), Ok(Some(0.0)));
    assert_eq!(at(json!({"hidden": true})), Ok(Some(0.0)));
    let question = json!({"question": {"text": "how many?", "choices": ["ten", "a thousand"]}});
    assert_eq!(at(question), Ok(Some(0.0)));
}

#[test]
fn a_control_says_how_many_share_its_number() {
    let per = |per: Value| {
        let mut asked = fields(count());
        asked.insert(
            "control".to_owned(),
            json!({"label": "young for each pair", "value": 6, "min": 1, "max": 8, "step": 1, "per": per}),
        );
        drawn(Value::Object(asked)).map(|picture| picture.data["control"]["per"].as_f64())
    };
    assert_eq!(per(Value::Null), Ok(Some(1.0)));
    assert_eq!(per(json!(2)), Ok(Some(2.0)));
    assert!(per(json!(0)).is_err());
}

#[test]
fn a_passage_is_the_books_own_words_or_nothing() {
    let found = drawn(json!({"kind": "passage", "quote": "the tide was loud at Saltmere", "lit": "loud"}));
    let found = found.unwrap_or_else(|reason| unreachable!("{reason}"));
    assert_eq!(found.source, Source::Quoted);
    let quote = "The tide was loud at Saltmere, and Jory never looked back.";
    assert_eq!(found.data["quote"], quote);
    assert!(found.data["text"].as_str().is_some_and(|page| page.contains(quote)));
    assert_eq!(found.data["lit"], "loud");
    assert_eq!(found.quoted.map(|one| one.chapter), Some(2));
    for quote in ["the tide was quiet at Saltmere", "the tide"] {
        assert_eq!(
            drawn(json!({"kind": "passage", "quote": quote})),
            Err("quote_not_found")
        );
    }
}

#[test]
fn the_books_edge_shows_where_names_are_and_claims_nothing_else() {
    let found = drawn(json!({"kind": "edge", "names": ["Jory", "Mara’s"], "quotes": ["Mara found the key beside"]}));
    let found = found.unwrap_or_else(|reason| unreachable!("{reason}"));
    assert_eq!(found.source, Source::Known);
    assert_eq!(found.data["people"][1]["id"], "Mara");
    assert_eq!(found.data["people"][0]["on"].as_array().map(Vec::len), Some(6));
    assert_eq!(found.data["chapters"].as_array().map(Vec::len), Some(3));
    assert_eq!(found.data["open"], "moment-1");
    assert_eq!(found.data["moments"][0]["who"], json!(["Mara"]));
    assert!(
        found.plain.starts_with("Jory is named in chapters 1, 2 and 3."),
        "{}",
        found.plain
    );
    assert_eq!(
        drawn(json!({"kind": "edge", "names": ["Corin"]})),
        Err("past_the_readers_place")
    );
}

#[test]
fn a_moment_says_who_is_in_it_however_the_book_writes_them() {
    let party = "Mr. Darcy bowed. They saw Mr. Darcy again. Darcy went to the window.";
    let book = with(&[party]);
    let moments: Vec<Excerpt> = book.find(&words("went to the window")).into_iter().collect();
    let found = edge(&book, &["Mr. Darcy".to_owned()], &moments, "", None);
    assert_eq!(found.data["moments"][0]["who"], json!(["Mr. Darcy"]));
    assert_eq!(found.data["moments"][0]["quote"], "Darcy went to the window.");
}

#[test]
fn a_name_seen_once_or_twice_shows_no_pages() {
    let found = edge(&book(), &["Saltmere".to_owned()], &[], "", None);
    assert_eq!(found.data["people"][0]["on"], json!([]));
}

#[test]
fn ties_say_what_is_quoted_read_or_imagined() {
    let ties = |links: Value| {
        drawn(
            json!({"kind": "ties", "links": links, "nodes": [{"name": "Jory", "detail": "keeps the key"},
            {"name": "Mara"}, {"name": "the key", "hidden": true}]}),
        )
    };
    let read = ties(json!([{"from": "Jory", "to": "Mara", "label": "hides it from her"}]));
    assert!(
        matches!(read, Ok(one) if one.source == Source::Reading && one.data["focus"] == "Jory"
        && one.plain == "Jory and Mara: hides it from her.")
    );
    let whatif = ties(json!([{"from": "Jory", "to": "the key", "label": "loses it", "cause": true, "imagined": true}]));
    assert!(matches!(whatif, Ok(one) if one.source == Source::WhatIf && !one.plain.contains("key")));
    let quoted = ties(json!([{"from": "Jory", "to": "Mara", "quote": "She told Jory nothing at all"}]));
    assert!(matches!(quoted, Ok(one) if one.data["links"][0]["source"] == "quoted" && one.quoted.is_some()));
    assert_eq!(ties(json!([{"from": "Jory", "to": "Corin"}])), Err("invalid_picture"));
    let label = json!([{"from": "Jory", "to": "Mara", "label": "is really Corin's son"}]);
    assert_eq!(ties(label), Err("past_the_readers_place"));
}

#[test]
fn a_name_in_ties_carries_the_quote_that_tells_of_it_unless_that_gives_a_hidden_name_away() {
    let lines = |hidden: bool| {
        let quote = "She told Jory nothing at all";
        let found = drawn(
            json!({"kind": "ties", "nodes": [{"name": "Jory"}, {"name": "Mara"}, {"name": "nothing", "hidden": hidden}],
            "links": [{"from": "Jory", "to": "Mara", "quote": quote}, {"from": "Jory", "to": "nothing"}]}),
        );
        let found = found.unwrap_or_else(|reason| unreachable!("{reason}"));
        [0, 1].map(|at| found.data["nodes"][at]["line"].clone())
    };
    let told = "She told Jory nothing at all about it.";
    assert_eq!(lines(false), [json!(told), json!("")], "Mara isn't named in it");
    assert_eq!(lines(true), [json!(""), json!("")]);
}

#[test]
fn a_pictures_words_never_hold_a_hidden_name() {
    let plain = |title: &str, hidden: bool, others: Value| {
        let mut links = vec![json!({"from": "Jory", "to": "Mara", "label": "keeps the key from her"})];
        links.extend(others.as_array().into_iter().flatten().cloned());
        let found = drawn(json!({"kind": "ties", "title": title, "links": links,
            "nodes": [{"name": "Jory"}, {"name": "Mara", "hidden": hidden}, {"name": "the key"}]}));
        let found = found.unwrap_or_else(|reason| unreachable!("{reason}"));
        assert_eq!(found.data["blanks"], if hidden { json!(["Mara"]) } else { json!([]) });
        assert!(
            found.data["nodes"].to_string().contains("Mara"),
            "the app itself needs it"
        );
        found.plain
    };
    let key = json!([{"from": "Jory", "to": "the key", "label": "keeps it"}]);
    let told = "Jory and the key: keeps it.";
    let shown = plain("who trusts Mara", false, key.clone());
    assert_eq!(
        shown,
        format!("Who trusts Mara. Jory and Mara: keeps the key from her. {told}")
    );
    assert_eq!(
        plain("who trusts whom", true, key.clone()),
        format!("Who trusts whom. {told}")
    );
    for title in ["who trusts Mara", "who trusts MARA"] {
        assert_eq!(plain(title, true, key.clone()), told);
    }
    let named = json!([{"from": "Jory", "to": "the key", "label": "mara wants it"}]);
    let nothing = "Some names are hidden until the reader says them.";
    assert_eq!(plain("who trusts Mara", true, named), nothing);
}

#[test]
fn the_books_edge_says_how_much_is_unread() {
    let left = |book: &Book| {
        let found = edge(book, &["Jory".to_owned()], &[], "", None);
        found.data["left"].as_f64().unwrap_or(-1.0)
    };
    let (three, one) = (
        left(&book()),
        left(&with(&["Jory keeps the key. Jory slept. Jory woke."])),
    );
    assert!(0.0 < three && three < one && one < 1.0, "{three} {one}");
}

fn listed_fields(shapes: &[(&str, Shape)], under: &str, into: &mut BTreeSet<String>) {
    for (name, shape) in shapes {
        let path = format!("{under}.{name}");
        if let Shape::Row(fields) | Shape::Rows(_, fields) = shape {
            listed_fields(fields, &path, into);
        }
        into.insert(path);
    }
}

fn filled_fields(value: &Value, under: &str, into: &mut BTreeSet<String>) {
    match value {
        Value::Object(fields) => {
            for (name, value) in fields {
                let path = format!("{under}.{name}");
                filled_fields(value, &path, into);
                into.insert(path);
            }
        }
        Value::Array(rows) => rows.iter().for_each(|row| filled_fields(row, under, into)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

#[test]
fn the_server_fills_every_field_on_the_card_list_and_no_other() {
    let question = json!({"text": "how many by then?", "choices": ["ten", "a thousand"]});
    let whole = [
        json!({"kind": "passage", "quote": "the tide was loud at Saltmere", "lit": "loud", "echo": "Mara asked him twice"}),
        json!({"kind": "edge", "title": "the key", "names": ["Jory", "Mara"], "quotes": ["Mara found the key beside"]}),
        json!({"kind": "ties", "title": "the key", "lit": "Mara", "nodes": [{"name": "Jory", "detail": "keeps the key"},
            {"name": "Mara"}], "links": [{"from": "Jory", "to": "Mara", "label": "hides it from her"}]}),
        json!({"kind": "place", "summary": "the stair goes down to the water", "quote": "the tide was loud at Saltmere",
            "places": [{"name": "Saltmere", "x": 1, "y": 20}], "people": [{"name": "Jory", "at": "Saltmere"}],
            "ways": [{"path": [[0, 0], [50, 60]]}], "waters": [{"path": [[0, 0], [9, 9]], "width": 9}], "rise": 0.5}),
        fields(count())
            .into_iter()
            .chain([("kept".to_owned(), json!(0.5))])
            .collect(),
    ];
    let mut drawn_kinds = Vec::new();
    for mut asked in whole {
        asked["question"] = question.clone();
        let found = drawn(asked).unwrap_or_else(|reason| unreachable!("{reason}"));
        let (mut listed, mut filled) = (BTreeSet::new(), BTreeSet::new());
        listed_fields(cards::fields(found.kind), "", &mut listed);
        listed_fields(EVERY, "", &mut listed);
        filled_fields(&Value::Object(found.data), "", &mut filled);
        assert_eq!(filled, listed, "{:?}", found.kind);
        drawn_kinds.push(found.kind);
    }
    assert_eq!(drawn_kinds, Kind::ALL);
}

#[test]
fn a_place_stays_on_its_chart() {
    let place = |x: f64| {
        drawn(
            json!({"kind": "place", "summary": "the stair goes down to the water", "quote": "the tide was loud at Saltmere",
            "places": [{"name": "Saltmere", "x": x, "y": 20}], "people": [{"name": "Jory", "at": "Saltmere"}],
            "ways": [{"path": [[0, 0], [50, 60]], "state": "imagined"}]}),
        )
    };
    assert!(matches!(place(40.0), Ok(one) if one.source == Source::WhatIf && one.data["line"] != ""));
    assert_eq!(place(140.0), Err("invalid_picture"));
    assert_eq!(
        drawn(json!({"kind": "place", "places": [{"name": "Saltmere", "x": 1, "y": 1}]})),
        Err("invalid_picture")
    );
}

#[test]
fn a_count_takes_the_readers_value_over_the_agents() {
    let value = |moved| {
        let one = draw(&book(), &fields(count()), moved).unwrap_or_else(|unmet| unreachable!("{}", unmet.words));
        one.data["control"]["value"].as_f64()
    };
    assert_eq!(value(None), Some(2.0));
    assert_eq!(value(Some(5.0)), Some(5.0));
    assert_eq!(value(Some(50.0)), Some(6.0), "never outside the control");
    let mut endless = count();
    endless["every"] = json!(0);
    assert_eq!(drawn(endless), Err("invalid_picture"));
}

#[test]
fn a_question_holds_back_over_any_picture() {
    let mut asked = count();
    asked["question"] = json!({"text": "how many by then?", "choices": ["ten", "a thousand"]});
    assert!(matches!(drawn(asked), Ok(one) if one.data["ask"]["choices"][1]["text"] == "A thousand"));
    let mut one = count();
    one["question"] = json!({"text": "how many?", "choices": ["ten"]});
    assert_eq!(drawn(one), Err("invalid_picture"));
    let mut cleared = count();
    cleared["question"] = json!({"text": ""});
    assert!(matches!(drawn(cleared), Ok(one) if one.data["ask"].is_null()));
}

#[test]
fn anything_else_is_refused_with_words_the_agent_can_use() {
    assert_eq!(drawn(json!({"kind": "web page"})), Err("invalid_picture"));
    assert_eq!(
        drawn(json!({"kind": "count", "link": "https://elsewhere.example"})),
        Err("invalid_picture")
    );
    let refused = draw(
        &book(),
        &fields(
            json!({"kind": "ties", "title": "Corin's plan", "nodes": [{"name": "Jory"},
        {"name": "Mara"}], "links": [{"from": "Jory", "to": "Mara"}]}),
        ),
        None,
    );
    assert!(matches!(refused, Err(unmet) if unmet.words.contains("Corin")));
}
