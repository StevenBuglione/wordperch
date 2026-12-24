use serde_json::Value;
use wordperch_harness::terminal::{Spoken, Talker};

const ASKED: (&str, &str) = ("<USER_REQUEST>", "</USER_REQUEST>");
const EARLIER: (&str, &str) = ("<voice_call_context>", "</voice_call_context>");

#[derive(Debug)]
pub(crate) enum Screen {}

impl Talker for Screen {
    const READY: &'static [&'static str] = &["idle"];
    const SIGNED_OUT: &'static [&'static str] = &["authenticating"];

    fn spoken(line: &str) -> Option<Spoken> {
        let step: Value = serde_json::from_str(line).ok()?;
        let field = |name: &str| step.get(name).and_then(Value::as_str);
        let said = without_context(asked(field("text").or_else(|| field("content"))?));
        if said.is_empty() {
            return None;
        }
        match field("type")? {
            "USER_INPUT" => Some(Spoken::Reader(said)),
            "PLANNER_RESPONSE" => Some(Spoken::Program(said)),
            _ => None,
        }
    }
}

fn asked(text: &str) -> &str {
    let (open, close) = ASKED;
    let inside = text.split_once(open).map(|(_, rest)| rest);
    inside.map_or(text, |rest| rest.rsplit_once(close).map_or(rest, |(asked, _)| asked))
}

fn without_context(text: &str) -> String {
    let (open, close) = EARLIER;
    let kept = text.split_once(open).map(|(before, rest)| {
        let after = rest.split_once(close).map_or("", |(_, after)| after);
        format!("{before}{after}")
    });
    kept.as_deref().unwrap_or(text).trim().to_owned()
}
