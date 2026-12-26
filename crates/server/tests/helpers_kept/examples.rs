use std::path::PathBuf;

use serde_json::Value;
use wordperch_creations::Creations as Made;
use wordperch_creations_api::Creations as _;
use wordperch_creations_api::run::Language;
use wordperch_helpers_api::Helpers as _;

use crate::Kept;

fn bones(value: &Value) -> Value {
    const WORDS: [&str; 6] = ["name", "label", "text", "empty", "press", "note"];
    match value {
        Value::Object(map) => map
            .iter()
            .map(|(key, value)| {
                let word = WORDS.contains(&key.as_str()) && value.is_string();
                (key.clone(), if word { Value::Null } else { bones(value) })
            })
            .collect(),
        Value::Array(all) => all.iter().map(bones).collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => value.clone(),
    }
}

#[test]
fn each_example_does_the_same_in_both_languages() {
    let english = Kept::examples(Language::English);
    let spanish = Kept::examples(Language::Spanish);
    assert_eq!(english.len(), spanish.len());
    for ((name, english), (same, spanish)) in english.iter().zip(spanish) {
        assert_eq!(name, same);
        assert!(Made::read(english).is_ok() && Made::read(spanish).is_ok(), "{name}");
        let read = |text: &str| bones(&serde_json::from_str(text).unwrap());
        assert_eq!(read(english), read(spanish), "{name}");
        assert_ne!(english, spanish, "{name}");
    }
}

#[test]
fn the_shipped_ones_are_the_ones_the_format_is_tried_with() {
    for (name, text) in Kept::examples(Language::English) {
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/creations")
            .join(format!("{name}.json"));
        assert_eq!(std::fs::read_to_string(fixture).unwrap(), *text, "{name}");
    }
}
