use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use wordperch_intelligence_api::voice::pictures::{Loaded, Sketches as _};
use wordperch_voice_api::LiveTools as _;

use super::super::Writing;
use super::super::book::tests::read;
use super::*;

fn writing() -> (Writing, Arc<AtomicUsize>) {
    let loads = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&loads);
    let writing = Writing::new(Box::new(move || {
        counted.fetch_add(1, Ordering::Relaxed);
        let (scope, title, ahead) = read();
        Some(Loaded {
            scope,
            title: title.to_owned(),
            ahead,
        })
    }));
    (writing, loads)
}

fn drawn(name: &str, focus: &str) -> String {
    json!({"picture": name, "kind": "ties", "focus": focus, "nodes": [{"name": "Jory"}, {"name": "Mara"}],
        "links": [{"from": "Jory", "to": "Mara", "label": "hides the key from her"}]})
    .to_string()
}

#[test]
fn each_picture_gets_a_key_and_the_book_is_read_only_for_the_first() {
    let (writing, loads) = writing();
    assert_eq!(
        writing.offered().iter().map(|tool| tool.name).collect::<Vec<_>>(),
        ["show"]
    );
    assert!(!writing.offered()[0].schema.contains("\"words\""));
    assert_eq!(loads.load(Ordering::Relaxed), 0);
    assert!(writing.call("show", &drawn("web", "Jory")).unwrap().contains("[p1]"));
    assert!(writing.call("show", &drawn("other", "Mara")).unwrap().contains("[p2]"));
    assert!(writing.call("show", &drawn("web", "Mara")).unwrap().contains("[p1]"));
    assert_eq!(loads.load(Ordering::Relaxed), 1);
    let pictures = writing.pictures();
    let surfaces: Vec<&str> = pictures.iter().filter_map(|one| one["surface"].as_str()).collect();
    assert_eq!(surfaces, ["agent-web", "agent-other"]);
}

#[test]
fn a_refused_picture_takes_no_key_and_three_are_the_most() {
    let (writing, _) = writing();
    let invented = json!({"picture": "line", "kind": "passage", "quote": "The moon fell into the sea at noon"});
    let refused = writing
        .call("show", &invented.to_string())
        .map_err(|unmet| unmet.reason);
    assert_eq!(refused, Err("quote_not_found"));
    assert_eq!(writing.pictures(), Vec::<Value>::new());
    for (at, name) in ["one", "two", "three"].into_iter().enumerate() {
        let told = writing.call("show", &drawn(name, "Jory")).unwrap();
        assert!(told.contains(&format!("[p{}]", at + 1)), "{told}");
    }
    let more = writing
        .call("show", &drawn("four", "Jory"))
        .map_err(|unmet| unmet.reason);
    assert_eq!(more, Err("too_many"));
    assert!(
        writing.call("show", &drawn("two", "Mara")).is_ok(),
        "one of them can still change"
    );
    let other = writing.call("ask", "{}").map_err(|unmet| unmet.reason);
    assert_eq!(other, Err("unknown_tool"));
}

#[test]
fn without_a_book_nothing_is_drawn() {
    let writing = Writing::new(Box::new(|| None));
    let refused = writing
        .call("show", &drawn("web", "Jory"))
        .map_err(|unmet| unmet.reason);
    assert_eq!(refused, Err("no_book"));
}
