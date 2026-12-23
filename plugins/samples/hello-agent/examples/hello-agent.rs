use std::io::{BufRead as _, Write as _};
use std::process::ExitCode;

const VERSION: &str = "1.0.0";

pub(crate) fn printed(arguments: &[String]) -> Option<String> {
    let first = arguments.first().map(String::as_str);
    (first == Some("--version")).then(|| format!("hello-agent {VERSION}"))
}

pub(crate) fn answered(line: &str) -> Vec<String> {
    let asked: serde_json::Value = serde_json::from_str(line).unwrap_or_default();
    let field = |name: &str| asked.get(name).and_then(serde_json::Value::as_str).unwrap_or_default();
    if field("kind") != "ask" {
        return vec![r#"{"kind":"error","reason":"unknown request"}"#.to_owned()];
    }
    let passage = field("prompt").lines().find_map(|line| line.strip_prefix("[1] "));
    let words = [
        "The passage says: ".to_owned(),
        passage.unwrap_or("nothing.").to_owned(),
    ];
    let thoughts = [("I look for ", false), ("the first passage.", true)];
    let thoughts = thoughts
        .iter()
        .map(|(text, last)| serde_json::json!({"kind": "thought", "text": text, "last": last}));
    let pieces = words
        .iter()
        .map(|text| serde_json::json!({"kind": "piece", "text": text}));
    let done = serde_json::json!({"kind": "done"});
    thoughts
        .chain(pieces)
        .chain([done])
        .map(|message| message.to_string())
        .collect()
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let mut out = std::io::stdout().lock();
    if let Some(version) = printed(&arguments) {
        return ExitCode::from(u8::from(writeln!(out, "{version}").is_err()));
    }
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        for message in answered(&line) {
            if writeln!(out, "{message}").and_then(|()| out.flush()).is_err() {
                return ExitCode::FAILURE;
            }
        }
    }
    ExitCode::SUCCESS
}
