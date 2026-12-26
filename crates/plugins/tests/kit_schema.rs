#![expect(clippy::expect_used, reason = "tests fail by panicking")]

use serde_json::{Value, json};
use wordperch_plugins::manifest::{
    self, API_MAJOR, EVENT_KINDS, EVENTS_PREFIX, HOST_PATTERN, ID_PATTERN, KNOWN, Manifest, NETWORK_PREFIX,
    SETTING_KEY_PATTERN, SettingType, VERSION_PATTERN,
};

fn schema() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/plugin-kit/plugin.schema.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("the schema")).expect("JSON")
}

fn pattern(property: &Value) -> &str {
    let text = property["pattern"].as_str().expect("a pattern");
    text.strip_prefix('^')
        .and_then(|rest| rest.strip_suffix('$'))
        .expect("an anchored pattern")
}

fn texts(list: &Value) -> Vec<&str> {
    list.as_array()
        .expect("a list")
        .iter()
        .map(|item| item.as_str().expect("text"))
        .collect()
}

#[test]
fn the_patterns_are_the_hosts() {
    let schema = schema();
    let properties = &schema["properties"];
    assert_eq!(pattern(&properties["id"]), ID_PATTERN);
    assert_eq!(pattern(&properties["version"]), VERSION_PATTERN);
    let setting = &properties["settings"]["items"]["properties"];
    assert_eq!(pattern(&setting["key"]), SETTING_KEY_PATTERN);

    let permissions = properties["permissions"]["items"]["anyOf"].as_array().expect("anyOf");
    let constants: Vec<&str> = permissions.iter().filter_map(|p| p["const"].as_str()).collect();
    assert_eq!(constants, KNOWN);
    let network = permissions
        .iter()
        .find(|p| p.get("pattern").is_some())
        .expect("network:");
    assert_eq!(pattern(network), format!("{NETWORK_PREFIX}{HOST_PATTERN}"));
    let events = permissions.iter().find(|p| p.get("enum").is_some()).expect("events:");
    let kinds: Vec<String> = EVENT_KINDS
        .iter()
        .map(|kind| format!("{EVENTS_PREFIX}{kind}"))
        .collect();
    assert_eq!(texts(&events["enum"]), kinds);
    for permission in constants.iter().copied().chain(kinds.iter().map(String::as_str)) {
        assert!(manifest::known_permission(permission), "{permission}");
    }

    let types = texts(&setting["type"]["enum"]);
    assert_eq!(types.len(), 3);
    for kind in types {
        serde_json::from_value::<SettingType>(json!(kind)).expect("a setting type");
    }
    assert!(serde_json::from_value::<SettingType>(json!("NUMBER")).is_err());
}

#[test]
fn the_api_and_the_fields_are_the_hosts() {
    let schema = schema();
    let properties = schema["properties"].as_object().expect("properties");
    assert_eq!(properties["api"]["const"], json!(API_MAJOR));
    assert!(!properties.contains_key("main"), "a WebAssembly plugin names no class");

    let required = texts(&schema["required"]);
    let mut full = json!({
        "id": "anki-export", "name": "Anki export", "version": "1.0.0", "api": 2, "apiMinor": 1,
        "description": "Sends your highlights to Anki.", "author": "A reader",
        "permissions": ["network:anki.example", "events:highlight.created", "network:service"],
        "provides": [],
        "service": {"label": "Anki", "help": "Its address.", "key": "OPTIONAL", "keyHeader": "BEARER", "paths": ["v1/"]},
        "data": {"sends": "Highlights", "to": "Anki", "kept": "Nothing", "paidBy": "NOBODY", "signIn": "OWNER_KEY"},
        "reads": [],
        "settings": [{"key": "deck", "label": "Deck", "type": "TEXT", "required": true, "help": "The deck's name."}],
        "harness": null, "voice": null, "music": null, "video": null, "folders": null, "backupStorage": null, "facts": null
    });
    let parsed: Manifest = serde_json::from_value(full.clone()).expect("every field reads");
    assert_eq!(parsed.problems(), Vec::<String>::new());
    let agent: Value =
        serde_json::from_str(include_str!("../../../plugins/samples/hello-agent/plugin.json")).expect("the sample");
    full["harness"] = agent["harness"].clone();
    let fields: Vec<&str> = full
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect();
    let mut listed: Vec<&str> = properties.keys().map(String::as_str).collect();
    listed.sort_unstable();
    let mut sorted = fields.clone();
    sorted.sort_unstable();
    assert_eq!(listed, sorted, "the example names every field the schema has");
    for field in fields {
        let mut without = full.clone();
        without.as_object_mut().expect("an object").remove(field);
        let read = serde_json::from_value::<Manifest>(without);
        assert_eq!(read.is_err(), required.contains(&field), "{field}");
    }
}
