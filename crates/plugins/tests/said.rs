#![expect(clippy::expect_used, clippy::indexing_slicing, reason = "tests fail by panicking")]

use std::collections::BTreeSet;

use serde_json::Value;
use wordperch_core::language::Language;
use wordperch_plugins::shelf::said;

const NAMES: [&str; 3] = ["Anthropic", "OpenAI", "openlibrary.org"];

fn told(part: &Value, keys: &[&str], written: &mut BTreeSet<String>) {
    let texts = keys.iter().filter_map(|key| part[*key].as_str());
    written.extend(texts.filter(|text| !text.is_empty()).map(str::to_owned));
}

fn written_by_our_plugins() -> BTreeSet<String> {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugins/contract-fixtures");
    let mut written = BTreeSet::new();
    for file in std::fs::read_dir(folder).expect("the fixtures") {
        let path = file.expect("a file").path();
        if path.extension().is_none_or(|kind| kind != "json") {
            continue;
        }
        let plugin: Value = serde_json::from_slice(&std::fs::read(path).expect("a fixture")).expect("JSON");
        told(&plugin["data"], &["sends", "to", "kept"], &mut written);
        told(&plugin["folders"], &["label", "help"], &mut written);
        told(&plugin["service"], &["label", "help"], &mut written);
        for setting in plugin["settings"].as_array().into_iter().flatten() {
            told(setting, &["label", "help"], &mut written);
        }
    }
    written
}

#[test]
fn what_our_own_plugins_send_and_ask_for_is_said_in_spanish() {
    let mut written = written_by_our_plugins();
    for name in NAMES {
        assert!(written.remove(name), "{name}");
    }
    assert!(!written.is_empty());
    let kept: Vec<&String> = written
        .iter()
        .filter(|text| said((*text).clone(), Language::Spanish) == **text)
        .collect();
    assert!(kept.is_empty(), "{kept:#?}");
    for text in &written {
        assert_eq!(said(text.clone(), Language::English), *text);
    }
}
