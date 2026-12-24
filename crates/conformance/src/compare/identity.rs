use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use serde_json::Value;

pub const RANDOM: &[&str] = &[
    "ciphertext",
    "nonce",
    "salt",
    "secret",
    "token_hash",
    "sealed",
    "encrypted",
    "wrapped_key",
    "verifier",
    "owner_session",
    "digest",
    "hint",
    "login",
    "password_hash",
];

pub const RANDOM_QUERY: &[&str] = &[
    "state",
    "nonce",
    "code",
    "code_challenge",
    "code_verifier",
    "session_state",
    "logout_hint",
    "id_token_hint",
];

#[derive(Debug)]
pub struct Ids {
    numbers: HashMap<String, usize>,
    next: usize,
    frozen: bool,
    shared: Arc<HashSet<String>>,
}

impl Ids {
    pub fn new(shared: Arc<HashSet<String>>) -> Self {
        Self {
            numbers: HashMap::new(),
            next: 1,
            frozen: false,
            shared,
        }
    }

    #[must_use]
    pub fn frozen(&self) -> Self {
        Self {
            numbers: self.numbers.clone(),
            next: self.next,
            frozen: true,
            shared: Arc::clone(&self.shared),
        }
    }

    pub const fn mark(&self) -> usize {
        self.next
    }

    pub fn forget_since(&mut self, mark: usize) {
        self.numbers.retain(|_, number| *number < mark);
        self.next = mark;
    }

    pub(super) fn label(&mut self, value: &str) -> String {
        if self.shared.contains(value) {
            return value.to_owned();
        }
        if let Some(number) = self.numbers.get(value) {
            return format!("<id{number}>");
        }
        if self.frozen {
            return "<new id>".to_owned();
        }
        let number = self.next;
        self.next += 1;
        self.numbers.insert(value.to_owned(), number);
        format!("<id{number}>")
    }
}

pub fn identifiers<S: std::hash::BuildHasher>(value: &Value, out: &mut HashSet<String, S>) {
    match value {
        Value::String(text) => {
            if is_identifier(text) {
                out.insert(text.clone());
            }
            for token in tokens(text) {
                let (_, id) = split_uuid(token);
                if is_identifier(id) {
                    out.insert(id.to_owned());
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|v| identifiers(v, out)),
        Value::Object(map) => map.values().for_each(|v| identifiers(v, out)),
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

pub(super) fn tokens(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, c) in text.char_indices() {
        let inside =
            c.is_ascii_alphanumeric() || c == '-' || (c == '_' && start.is_some_and(|s| prefixed(&text[s..i])));
        match (inside, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                out.push(&text[s..i]);
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        out.push(&text[s..]);
    }
    out
}

pub(super) fn split_uuid(token: &str) -> (&str, &str) {
    match token.len().checked_sub(36) {
        Some(at) if at > 1 && token.as_bytes().get(at - 1) == Some(&b'-') && is_identifier(&token[at..]) => {
            token.split_at(at)
        }
        _ => ("", token),
    }
}

const PREFIXED: &[&str] = &["shelf-", "font-"];

fn prefixed(token: &str) -> bool {
    PREFIXED.iter().any(|p| token.starts_with(p))
}

pub(super) fn is_identifier(text: &str) -> bool {
    let random = PREFIXED.iter().any(|p| {
        text.strip_prefix(p).is_some_and(|rest| {
            rest.len() == 16
                && rest
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        })
    });
    let dated = text
        .strip_prefix("date-")
        .is_some_and(|rest| rest.len() == 8 && rest.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')));
    if random || dated {
        return true;
    }
    let uuid = text.len() == 36
        && text.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        });
    let hex = text.len() >= 24 && text.bytes().all(|b| b.is_ascii_hexdigit());
    uuid || hex
}

pub fn is_time_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [
        "at", "time", "date", "created", "updated", "expires", "expiry", "seen", "since", "until", "started", "ended",
        "deadline", "epoch",
    ]
    .iter()
    .any(|end| lower.ends_with(end))
        || lower.ends_with("_ms")
        || lower.ends_with("millis")
        || lower == "elapsedms"
        || lower == "hour"
}

pub(super) fn is_random_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    RANDOM.iter().any(|r| lower.contains(r))
}

pub(super) fn looks_like_iso_time(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() >= 19 && bytes.get(4) == Some(&b'-') && bytes.get(10) == Some(&b'T')
}
