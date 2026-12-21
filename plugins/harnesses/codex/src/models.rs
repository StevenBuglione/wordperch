use std::collections::BTreeSet;

use serde_json::{Map, Value};
use wordperch_harness::Model;

const MOST_LABEL: usize = 60;
const MOST_ABOUT: usize = 140;

fn text<'a>(model: &'a Map<String, Value>, name: &str) -> Option<&'a str> {
    model.get(name)?.as_str()
}

fn cut(text: &str, units: usize) -> String {
    let mut used = 0;
    text.chars()
        .take_while(|c| {
            used += c.len_utf16();
            used <= units
        })
        .collect()
}

fn slug(id: &str) -> bool {
    (1..=100).contains(&id.len())
        && id.starts_with(|first: char| first.is_ascii_alphanumeric())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b':' | b'-'))
}

fn read(model: &Map<String, Value>) -> Option<(i64, Model)> {
    if text(model, "visibility") != Some("list") {
        return None;
    }
    let id = text(model, "slug").filter(|id| slug(id))?;
    let list = |name: &str| model.get(name).and_then(Value::as_array);
    let context = model.get("context_window").and_then(Value::as_u64);
    let listed = Model {
        id: id.to_owned(),
        label: cut(text(model, "display_name").unwrap_or(id), MOST_LABEL),
        about: text(model, "description").map(|about| cut(about, MOST_ABOUT)),
        context: context
            .and_then(|size| u32::try_from(size).ok())
            .filter(|size| *size > 0),
        reasoning: list("supported_reasoning_levels").is_some_and(|levels| !levels.is_empty()),
        images: list("input_modalities").is_some_and(|inputs| inputs.iter().any(|input| input == "image")),
    };
    let priority = model.get("priority").and_then(Value::as_i64);
    Some((priority.unwrap_or(i64::MAX), listed))
}

pub(crate) fn listed(cache: &str) -> Vec<Model> {
    let cache: Value = serde_json::from_str(cache).unwrap_or_default();
    let models = cache.get("models").and_then(Value::as_array);
    let mut ranked: Vec<(i64, Model)> = models
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .filter_map(read)
        .collect();
    ranked.sort_by_key(|(priority, _)| *priority);
    let mut seen = BTreeSet::new();
    ranked
        .into_iter()
        .map(|(_, model)| model)
        .filter(|model| seen.insert(model.id.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_list_keeps_codexs_own_order() {
        let cache = json!({"fetched_at": "2026-01-01T00:00:00Z", "models": [
            {"slug": "gpt-late", "display_name": "Late", "visibility": "list", "priority": 9},
            {"slug": "gpt-hidden", "visibility": "hide", "priority": 0},
            {"slug": "gpt-first", "display_name": "First", "description": "Fast", "visibility": "list", "priority": 1,
             "context_window": 272_000, "supported_reasoning_levels": [{"effort": "low"}],
             "input_modalities": ["text", "image"]},
            {"slug": "gpt-late", "display_name": "Again", "visibility": "list", "priority": 10},
            {"slug": "bad slug", "visibility": "list"}
        ]});
        let [first, late] = listed(&cache.to_string())
            .try_into()
            .unwrap_or_else(|other| panic!("{other:?}"));
        assert_eq!((first.id.as_str(), late.id.as_str()), ("gpt-first", "gpt-late"));
        assert!(first.reasoning && first.images);
        assert_eq!(first.context, Some(272_000));
        assert_eq!(late.label, "Late");
        assert_eq!(listed("not json"), []);
    }
}
