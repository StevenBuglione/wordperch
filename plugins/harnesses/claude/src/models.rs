use std::collections::BTreeSet;

use serde_json::{Map, Value};
use wordperch_harness::Model;

const LONG: &str = "[1m]";
const MOST_ID: usize = 100;
const MOST_ABOUT: usize = 140;

type Object = Map<String, Value>;

fn text<'a>(model: &'a Object, name: &str) -> Option<&'a str> {
    model.get(name)?.as_str()
}

fn known(id: &str) -> bool {
    let plain = id.strip_suffix(LONG).unwrap_or(id);
    (1..=MOST_ID).contains(&plain.len())
        && plain
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
}

fn named(resolved: &str) -> Option<String> {
    let plain = resolved.strip_suffix(LONG).unwrap_or(resolved);
    let mut words = plain.strip_prefix("claude-")?.split('-');
    let family = words.next()?;
    let mut letters = family.chars();
    let first = letters.next().filter(char::is_ascii_lowercase)?;
    let numbers: Vec<&str> = words
        .take_while(|word| word.len() <= 2 && word.bytes().all(|b| b.is_ascii_digit()))
        .collect();
    let family = format!("{}{}", first.to_ascii_uppercase(), letters.as_str());
    let version = numbers.join(".");
    Some(if version.is_empty() {
        family
    } else {
        format!("{family} {version}")
    })
}

fn about(description: &str, label: &str) -> Option<String> {
    let said: Vec<&str> = description
        .split(" · ")
        .map(str::trim)
        .filter(|part| !part.is_empty() && *part != label && !part.contains('$'))
        .collect();
    let said: String = said.join(". ").chars().take(MOST_ABOUT).collect();
    (!said.is_empty()).then(|| if said.ends_with('.') { said } else { format!("{said}.") })
}

fn read(model: &Object) -> Option<Model> {
    let id = text(model, "value").filter(|id| *id != "default" && known(id))?;
    let resolved = text(model, "resolvedModel").filter(|id| known(id)).unwrap_or(id);
    let name = named(resolved).or_else(|| text(model, "displayName").map(str::to_owned))?;
    let long = id.ends_with(LONG) || resolved.ends_with(LONG);
    let about = text(model, "description").and_then(|said| about(said, &name));
    Some(Model {
        id: id.to_owned(),
        label: if long { format!("{name} (1M context)") } else { name },
        about,
        context: long.then_some(1_000_000),
        reasoning: model.get("supportsEffort") == Some(&Value::Bool(true)),
        images: false,
    })
}

fn offered(line: &str) -> Option<Vec<Value>> {
    let reply: Value = serde_json::from_str(line).ok()?;
    if reply.get("type")? != "control_response" {
        return None;
    }
    reply
        .get("response")?
        .get("response")?
        .get("models")?
        .as_array()
        .cloned()
}

pub(crate) fn listed(printed: &str) -> Vec<Model> {
    let mut seen = BTreeSet::new();
    let offered = printed.lines().find_map(offered).unwrap_or_default();
    let models = offered.iter().filter_map(Value::as_object).filter_map(read);
    models.filter(|model| seen.insert(model.id.clone())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn printed(models: &Value) -> String {
        let opening = json!({"type": "system", "subtype": "ui_invalidate"});
        let reply = json!({"type": "control_response", "response": {"subtype": "success", "request_id": "1",
            "response": {"commands": [], "models": models}}});
        format!("{opening}\n{reply}\n")
    }

    #[test]
    fn models_carry_the_names_and_versions_claude_reports() {
        let models = listed(&printed(&json!([
            {"value": "default", "resolvedModel": "claude-opus-5-5", "displayName": "Default (recommended)"},
            {"value": "opus", "resolvedModel": "claude-opus-5-5", "displayName": "Opus", "supportsEffort": true,
             "description": "Opus 5.5 · Best for everyday, complex tasks · $4/$20 per Mtok"},
            {"value": "sonnet[1m]", "resolvedModel": "claude-sonnet-5-5[1m]", "displayName": "Sonnet"},
            {"value": "haiku", "resolvedModel": "claude-haiku-4-5-20251001", "displayName": "Haiku"},
            {"value": "haiku", "resolvedModel": "claude-haiku-4-5-20251001", "displayName": "Again"},
            {"value": "bad model", "displayName": "Bad"}
        ])));
        let shown: Vec<(&str, &str)> = models.iter().map(|m| (m.id.as_str(), m.label.as_str())).collect();
        assert_eq!(
            shown,
            [
                ("opus", "Opus 5.5"),
                ("sonnet[1m]", "Sonnet 5.5 (1M context)"),
                ("haiku", "Haiku 4.5")
            ]
        );
        let about = models.first().and_then(|opus| opus.about.as_deref());
        assert_eq!(about, Some("Best for everyday, complex tasks."));
        assert_eq!(models.get(1).and_then(|sonnet| sonnet.context), Some(1_000_000));
    }

    #[test]
    fn anything_else_lists_nothing() {
        assert_eq!(listed("not json"), []);
        assert_eq!(listed(&json!({"type": "result", "models": []}).to_string()), []);
    }
}
