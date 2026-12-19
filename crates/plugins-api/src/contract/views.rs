use serde_json::{Value, json};

use super::held;
use crate::view::{ViewNode, limits};

fn tree(value: &Value) -> Result<ViewNode, String> {
    held("a tree", ViewNode::from_json(&value.to_string()))
}

fn text(length: usize) -> Value {
    json!({ "type": "text", "text": "é".repeat(length) })
}

fn section(title: &str, children: &[Value]) -> Value {
    json!({ "type": "section", "title": title, "children": children })
}

fn texts(count: usize) -> Vec<Value> {
    (0..count).map(|_| text(1)).collect()
}

fn judged(value: &Value, actions: &[&str]) -> Result<Vec<String>, String> {
    let actions: Vec<String> = actions.iter().map(|action| (*action).to_owned()).collect();
    Ok(tree(value)?.problems(&actions))
}

fn broad(last: usize) -> Value {
    let mut children: Vec<Value> = [limits::CHILDREN, limits::CHILDREN, limits::CHILDREN, last]
        .into_iter()
        .map(|count| section("Part", &texts(count)))
        .collect();
    children.push(text(1));
    section("Everything", &children)
}

pub fn trees_round_trip_and_keep_within_the_limits() -> Result<(), String> {
    let full = broad(limits::PARTS - 3 * limits::CHILDREN - 6);
    assert_eq!(judged(&full, &[])?, Vec::<String>::new());
    let long = section(
        &"é".repeat(limits::LABEL),
        &[
            text(limits::TEXT),
            json!({ "type": "row", "label": "é".repeat(limits::LABEL), "value": "é".repeat(limits::LABEL) }),
            json!({ "type": "link", "label": "Source", "url": "https://example.invalid/book" }),
            json!({ "type": "progress", "label": "Read", "value": 1.0 }),
            json!({ "type": "button", "label": "Refresh", "endpoint": "greeter/hello/Ada" }),
        ],
    );
    assert_eq!(judged(&long, &[])?, Vec::<String>::new());
    for value in [full, long] {
        let node = tree(&value)?;
        let written = node.to_json();
        assert_eq!(held("read back", ViewNode::from_json(&written))?, node);
        assert_eq!(held("written again", ViewNode::from_json(&written))?.to_json(), written);
        assert_eq!(node.to_raw().get(), written);
    }
    assert!(ViewNode::from_json(r#"{"type":"carousel"}"#).is_err());
    assert!(ViewNode::from_json("not json").is_err());
    Ok(())
}

pub fn trees_past_the_limits_are_judged() -> Result<(), String> {
    let parts = format!("the view has more than {} parts", limits::PARTS);
    assert_eq!(judged(&broad(limits::PARTS - 3 * limits::CHILDREN - 5), &[])?, [parts]);
    let deep = section("One", &[section("Two", &[section("Three", &[text(1)])])]);
    assert_eq!(
        judged(&deep, &[])?,
        [format!("sections nest deeper than {} levels", limits::DEPTH)]
    );
    assert_eq!(
        judged(&section("Wide", &texts(limits::CHILDREN + 1)), &[])?,
        [format!("a section has more than {} parts", limits::CHILDREN)]
    );
    assert_eq!(
        judged(&text(limits::TEXT + 1), &[])?,
        [format!("a text is over {} characters", limits::TEXT)]
    );
    let row = json!({ "type": "row", "label": "é".repeat(limits::LABEL + 1), "value": "" });
    assert_eq!(
        judged(&row, &[])?,
        [format!("a row's label is over {} characters", limits::LABEL)]
    );
    assert_eq!(judged(&section("  ", &texts(1)), &[])?, ["a section's title is blank"]);
    let plain = json!({ "type": "link", "label": "Plain", "url": "http://example.invalid/" });
    assert_eq!(
        judged(&plain, &[])?,
        ["a link must be an https address of at most 2000 characters"]
    );
    let over = json!({ "type": "progress", "label": "Read", "value": 1.5 });
    assert_eq!(judged(&over, &[])?, ["a progress value must be from 0 to 1"]);
    let outside = json!({ "type": "button", "label": "Go", "endpoint": "/greeter/../etc" });
    assert_eq!(
        judged(&outside, &[])?,
        ["a button's endpoint '/greeter/../etc' is not a plugin path"]
    );
    Ok(())
}

pub fn interactive_parts_name_declared_actions() -> Result<(), String> {
    let action = json!({ "type": "action", "label": "Add one", "action": "add" });
    assert_eq!(judged(&action, &["add"])?, Vec::<String>::new());
    assert_eq!(
        judged(&action, &["remove"])?,
        ["an action button names 'add', which the view doesn't declare"]
    );
    let toggle = json!({ "type": "toggle", "label": "Show", "action": "show", "on": true,
        "accessibilityLabel": " " });
    assert_eq!(judged(&toggle, &["show"])?, ["an accessibility label is blank"]);
    let options = json!([{ "value": "a", "label": "A" }, { "value": "b", "label": "B" }]);
    let choice = json!({ "type": "choice", "label": "Pick", "action": "pick", "options": options, "selected": "b" });
    assert_eq!(judged(&choice, &["pick"])?, Vec::<String>::new());
    let lonely = json!({ "type": "choice", "label": "Pick", "action": "pick",
        "options": [{ "value": "a", "label": "A" }], "selected": "z" });
    assert_eq!(
        judged(&lonely, &["pick"])?,
        [
            "a choice has 2 to 12 options",
            "a choice's selected value 'z' is not one of its options"
        ]
    );
    let repeated = json!({ "type": "choice", "label": "Pick", "action": "pick",
        "options": [{ "value": "a", "label": "A" }, { "value": "a", "label": "Again" }], "selected": "a" });
    assert_eq!(judged(&repeated, &["pick"])?, ["a choice's options repeat a value"]);
    Ok(())
}
