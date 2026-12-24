use serde_json::{Map, Value};
use wordperch_harness_api::{Failure, of_the_image, reason, setting};
use wordperch_signals::{Label, Name, Trace, Why, current};

const LONGEST: usize = 40;
const PARTS: usize = 3;
const UNNAMED: &str = "unnamed";

fn word(kind: &str) -> &str {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"._/".contains(&b);
    let known = !kind.is_empty() && kind.len() <= LONGEST && kind.bytes().all(plain);
    if known { kind } else { UNNAMED }
}

fn said<'a>(object: &'a Map<String, Value>, path: &[&str]) -> Option<&'a str> {
    let (last, before) = path.split_last()?;
    let mut inside = object;
    for name in before {
        inside = inside.get(*name)?.as_object()?;
    }
    inside.get(*last)?.as_str()
}

fn parts(object: &Map<String, Value>) -> Option<String> {
    let content = object.get("message")?.as_object()?.get("content")?.as_array()?;
    let mut kinds: Vec<&str> = Vec::new();
    for part in content {
        let kind = word(part.get("type").and_then(Value::as_str).unwrap_or_default());
        if !kinds.contains(&kind) && kinds.len() < PARTS {
            kinds.push(kind);
        }
    }
    (!kinds.is_empty()).then(|| kinds.join("-"))
}

pub fn form(line: &str) -> String {
    let Ok(object) = serde_json::from_str::<Map<String, Value>>(line) else {
        return "not_json".to_owned();
    };
    let outer = ["type", "method"].iter().find_map(|name| said(&object, &[name]));
    let answers = || ["error", "result"].into_iter().find(|name| object.contains_key(*name));
    let outer = word(outer.or_else(answers).unwrap_or_default());
    let within: [&[&str]; 4] = [
        &["subtype"],
        &["item", "type"],
        &["event", "type"],
        &["params", "update", "sessionUpdate"],
    ];
    let inner = within.iter().find_map(|path| said(&object, path));
    match inner.map(word).map(str::to_owned).or_else(|| parts(&object)) {
        Some(inner) => format!("{outer}/{inner}"),
        None => outer.to_owned(),
    }
}

fn plain(detail: Option<&str>) -> Why {
    let detail = detail.unwrap_or_default();
    Why {
        setting: setting(detail).map(Label::new),
        ..Why::plain(reason(detail))
    }
}

pub fn why(failure: &Failure) -> Why {
    let told = plain(failure.detail.as_deref());
    let Some(seen) = &failure.seen else {
        return told;
    };
    Why {
        frame: seen.frame.as_deref().map(Name::of),
        plugin: (!seen.plugin.is_empty()).then(|| (Name::of(&seen.plugin), Name::of(&seen.version))),
        program: (!seen.program.is_empty()).then(|| Name::of(&seen.program)),
        ..told
    }
}

pub(super) fn note(failure: &Failure) {
    if let Some(trace) = current() {
        trace.because(why(failure));
    }
}

pub fn supply(trace: &Trace, detail: Option<&str>) {
    trace.otherwise(plain(detail));
}

pub fn warn_of_the_image(program: &str, detail: Option<&str>) {
    let reason = reason(detail.unwrap_or_default());
    if of_the_image(reason) {
        tracing::warn!(
            program,
            reason,
            "a question was refused because the AI program's image can't be used"
        );
    }
}

#[cfg(test)]
mod tests {
    use wordperch_harness_api::{Problem, Seen};

    use super::*;

    #[test]
    fn a_form_is_made_of_types_and_never_of_words() {
        for (line, told) in [
            (r#"{"type":"tool_use_summary","summary":"Elinor"}"#, "tool_use_summary"),
            (r#"{"type":"system","subtype":"hook_started"}"#, "system/hook_started"),
            (
                r#"{"type":"user","message":{"content":[{"type":"text","text":"Elinor"},{"type":"text"},{"type":"image"}]}}"#,
                "user/text-image",
            ),
            (r#"{"type":"user","message":{"content":"Elinor"}}"#, "user"),
            (
                r#"{"type":"item.completed","item":{"type":"tool_call"}}"#,
                "item.completed/tool_call",
            ),
            (
                r#"{"method":"session/update","params":{"update":{"sessionUpdate":"plan"}}}"#,
                "session/update/plan",
            ),
            (r#"{"id":2,"error":{"message":"Elinor"}}"#, "error"),
            (
                r#"{"type":"Elinor walked","item":{"type":"ann@home"}}"#,
                "unnamed/unnamed",
            ),
            (r#"{"type":{"text":"Elinor"}}"#, "unnamed"),
            ("Elinor walked", "not_json"),
            (r#"["Elinor"]"#, "not_json"),
        ] {
            assert_eq!(form(line), told, "{line}");
            assert!(["unnamed/unnamed", told].contains(&Name::of(&form(line)).as_str()));
        }
    }

    #[test]
    fn what_a_plugin_writes_itself_is_never_kept() {
        let said = "Elinor walked to the harbour";
        let mut failure = Failure::new(Problem::Failed, said);
        failure.seen = Some(Box::new(Seen {
            frame: None,
            plugin: "a plugin of Ann's".to_owned(),
            version: "1.0.0".to_owned(),
            program: String::new(),
        }));
        let why = why(&failure);
        assert_eq!(why.reason.as_str(), "other");
        assert_eq!(why.plugin.unwrap().0.as_str(), "other");
        assert_eq!((why.frame, why.program), (None, None));
    }
}
