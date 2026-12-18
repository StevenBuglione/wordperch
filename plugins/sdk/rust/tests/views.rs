//! The SDK's view trees against the recorded vectors (`tests/fixtures/plugins/views.json`): every tree reads and
//! writes back byte for byte as the server sends it, and `problems()` finds exactly what the vectors list.

use serde_json::Value;
use wordperch_plugin::{ChoiceOption, ViewNode, view_limits};

fn vectors() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../tests/fixtures/plugins/views.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("views.json")).expect("JSON")
}

#[test]
fn every_tree_reads_and_writes_as_its_vectors_say() {
    let vectors = vectors();
    let trees = vectors["trees"].as_array().expect("trees");
    assert!(trees.len() >= 36, "{} trees", trees.len());
    for tree in trees {
        let name = tree["name"].as_str().expect("name");
        let json = tree["json"].as_str().expect("json");
        let node = ViewNode::from_json(json).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(node.to_json(), json, "{name}");
        let actions: Vec<&str> = tree["actions"]
            .as_array()
            .expect("actions")
            .iter()
            .map(|a| a.as_str().unwrap())
            .collect();
        let expected: Vec<&str> = tree["problems"]
            .as_array()
            .expect("problems")
            .iter()
            .map(|p| p.as_str().unwrap())
            .collect();
        assert_eq!(node.problems(&actions), expected, "{name}");
    }
}

#[test]
fn the_limits_match_the_vectors() {
    let limits = &vectors()["limits"];
    assert_eq!(limits["parts"], view_limits::PARTS);
    assert_eq!(limits["depth"], view_limits::DEPTH);
    assert_eq!(limits["children"], view_limits::CHILDREN);
    assert_eq!(limits["text"], view_limits::TEXT);
    assert_eq!(limits["label"], view_limits::LABEL);
}

#[test]
fn the_builders_write_what_the_server_sends() {
    let vectors = vectors();
    let named = |name: &str| -> String {
        let trees = vectors["trees"].as_array().unwrap();
        trees.iter().find(|t| t["name"] == name).unwrap()["json"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let greeter = ViewNode::section("Greeter", vec![ViewNode::text("Hi")]).with_footnote("As of today.");
    assert_eq!(greeter.to_json(), named("section with a footnote"));
    let count = ViewNode::button("Count", "count")
        .with_body(serde_json::json!({"by": 2, "note": "x", "nested": {"ok": true}, "nothing": null}))
        .primary();
    assert_eq!(count.to_json(), named("button with a body"));
    let add = ViewNode::action("Add", "add")
        .primary()
        .with_accessibility_label("Add one to the count");
    assert_eq!(add.to_json(), named("action with every field"));
    let summaries = ViewNode::toggle("Summaries", "flip", true)
        .with_description("Show chapter summaries.")
        .with_accessibility_label("Chapter summaries");
    assert_eq!(summaries.to_json(), named("toggle with every field"));
    let options = vec![ChoiceOption::new("short", "Short"), ChoiceOption::new("long", "Long")];
    let depth = ViewNode::choice("Depth", "pick", options, "short");
    assert_eq!(depth.to_json(), named("choice with defaults"));
    assert_eq!(ViewNode::chips(["Fiction", "History"]).to_json(), named("chips"));
    assert_eq!(ViewNode::row("Pages", "321").to_json(), named("row"));
}
