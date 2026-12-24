use serde_json::Value;
use wordperch_harness::terminal::{Spoken, Talker};

const REQUEST: &str = "USER_REQUEST";
const ASIDES: [&str; 3] = ["voice_instructions", "voice_call_context", "voice_barge_in_context"];
const CALL: &str = "talker_agent_context";

#[derive(Debug)]
pub(crate) enum Screen {}

impl Talker for Screen {
    const READY: &'static [&'static str] = &["idle"];
    const SIGNED_OUT: &'static [&'static str] = &["authenticating"];

    fn spoken(line: &str) -> Option<Spoken> {
        let step: Value = serde_json::from_str(line).ok()?;
        let field = |name: &str| step.get(name).and_then(Value::as_str);
        let text = field("text").or_else(|| field("content"))?;
        match field("type")? {
            "USER_INPUT" => asked(text).map(Spoken::Reader),
            "PLANNER_RESPONSE" if !works(&step) => plain(text).map(Spoken::Program),
            _ => None,
        }
    }
}

fn works(step: &Value) -> bool {
    let calls = step.get("tool_calls").and_then(Value::as_array);
    calls.is_some_and(|calls| !calls.is_empty())
}

enum Block<'a> {
    Missing,
    Unclosed,
    Whole {
        before: &'a str,
        inside: &'a str,
        after: &'a str,
    },
}

fn block<'a>(text: &'a str, name: &str) -> Block<'a> {
    let Some((before, rest)) = text.split_once(&format!("<{name}>")) else {
        return Block::Missing;
    };
    rest.split_once(&format!("</{name}>"))
        .map_or(Block::Unclosed, |(inside, after)| Block::Whole {
            before,
            inside,
            after,
        })
}

fn asked(text: &str) -> Option<String> {
    let request = match block(text, REQUEST) {
        Block::Missing => text,
        Block::Unclosed => return None,
        Block::Whole { inside, .. } => inside,
    };
    let request = ASIDES
        .iter()
        .try_fold(request.to_owned(), |text, name| without(text, name))?;
    match block(&request, CALL) {
        Block::Missing => plain(&request),
        Block::Unclosed => None,
        Block::Whole { before, inside, after } => {
            let known = !tagged(before) && !tagged(after);
            known.then(|| last_words(inside)).flatten()
        }
    }
}

fn without(mut text: String, name: &str) -> Option<String> {
    loop {
        text = match block(&text, name) {
            Block::Missing => return Some(text),
            Block::Unclosed => return None,
            Block::Whole { before, after, .. } => format!("{before}{after}"),
        };
    }
}

fn last_words(call: &str) -> Option<String> {
    let reader = |line: &str| {
        let (_, said) = line.trim().strip_prefix('[')?.split_once("] ")?;
        said.strip_prefix("user:").map(|words| words.trim().to_owned())
    };
    plain(&unquoted(&call.lines().rev().find_map(reader)?)?)
}

fn unquoted(words: &str) -> Option<String> {
    let cut = words.strip_suffix('-').unwrap_or(words);
    [words, cut, &format!("{words}\"")]
        .iter()
        .find_map(|quoted| serde_json::from_str(quoted).ok())
}

fn tagged(text: &str) -> bool {
    text.split('<').skip(1).any(|rest| {
        let name = rest.trim_start().trim_start_matches('/').trim_start();
        let known = [REQUEST, CALL]
            .iter()
            .chain(&ASIDES)
            .any(|known| name.starts_with(known));
        let close = rest.strip_prefix('/').unwrap_or(rest);
        known || close.starts_with(|first: char| first.is_ascii_alphabetic() || "!?".contains(first))
    })
}

fn plain(text: &str) -> Option<String> {
    let words = text.trim();
    (!words.is_empty() && !tagged(words)).then(|| words.to_owned())
}
