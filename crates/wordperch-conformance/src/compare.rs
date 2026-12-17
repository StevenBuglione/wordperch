//! Comparing two servers: the same scenarios on identical copies, their replies and their databases.
//!
//! Values that legitimately differ between two runs are normalised before comparing:
//! - identifiers (UUIDs, long hex ids, opaque tokens): each side numbers them in the order it first saw them, so
//!   `<id3>` is the third distinct identifier on both sides;
//! - times: keys or columns named like a time (`createdAt`, `updated_at`, `expires`, ...) with a number or an ISO
//!   date become `<time>`;
//! - the per-row random parts listed in [`RANDOM`], such as encryption nonces.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use serde_json::{Map, Value};

use crate::client::Exchange;

/// Columns or keys whose value is random per write on every correct server (an AEAD ciphertext with a fresh
/// nonce, a random salt, a fresh token hash). They are compared by presence only.
pub const RANDOM: &[&str] = &[
    "ciphertext",
    "nonce",
    "salt",
    "secret",
    "token_hash",
    "sealed",
    "encrypted",
    "wrapped_key",
];

/// Numbers each distinct identifier in order of first appearance.
#[derive(Debug)]
pub struct Ids {
    numbers: HashMap<String, usize>,
    /// Identifiers both sides have: they came from the shared starting copy and stay as they are, so one extra
    /// identifier on one side doesn't renumber everything after it.
    shared: Arc<HashSet<String>>,
}

impl Ids {
    pub fn new(shared: Arc<HashSet<String>>) -> Self {
        Self {
            numbers: HashMap::new(),
            shared,
        }
    }

    fn label(&mut self, value: &str) -> String {
        if self.shared.contains(value) {
            return value.to_owned();
        }
        let next = self.numbers.len() + 1;
        format!("<id{}>", self.numbers.entry(value.to_owned()).or_insert(next))
    }
}

/// Every identifier in a value, including those inside text.
pub fn identifiers<S: std::hash::BuildHasher>(value: &Value, out: &mut HashSet<String, S>) {
    match value {
        Value::String(text) => {
            if is_identifier(text) {
                out.insert(text.clone());
            }
            out.extend(
                text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
                    .filter(|t| is_identifier(t))
                    .map(str::to_owned),
            );
        }
        Value::Array(items) => items.iter().for_each(|v| identifiers(v, out)),
        Value::Object(map) => map.values().for_each(|v| identifiers(v, out)),
        _ => {}
    }
}

fn is_identifier(text: &str) -> bool {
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

/// A key or column that holds a time.
pub fn is_time_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [
        "at", "time", "date", "created", "updated", "expires", "seen", "since", "until", "started", "ended",
        "deadline", "epoch",
    ]
    .iter()
    .any(|end| lower.ends_with(end))
        || lower.ends_with("_ms")
        || lower.ends_with("millis")
}

fn is_random_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    RANDOM.iter().any(|r| lower.contains(r))
}

fn looks_like_iso_time(text: &str) -> bool {
    text.len() >= 19 && text.as_bytes()[4] == b'-' && text.as_bytes()[10] == b'T'
}

/// Replaces identifiers, times and random values, recursively. Also rewrites identifiers inside strings such as
/// paths (`/api/v2/bookmarks/<id2>`).
pub fn normalize(value: &Value, key: Option<&str>, ids: &mut Ids) -> Value {
    if let Some(key) = key {
        if is_random_name(key) && !value.is_null() {
            return Value::String("<random>".into());
        }
        if is_time_name(key) && (value.is_number() || value.as_str().is_some_and(looks_like_iso_time)) {
            return Value::String("<time>".into());
        }
    }
    match value {
        Value::String(text) => Value::String(normalize_text(text, ids)),
        Value::Array(items) => Value::Array(items.iter().map(|v| normalize(v, None, ids)).collect()),
        Value::Object(map) => {
            let mut out = Map::new();
            for (k, v) in map {
                out.insert(k.clone(), normalize(v, Some(k), ids));
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
}

/// Identifiers inside free text, split on the usual separators.
pub fn normalize_text(text: &str, ids: &mut Ids) -> String {
    if is_identifier(text) {
        return ids.label(text);
    }
    if looks_like_iso_time(text) && text.len() <= 35 {
        return "<time>".into();
    }
    let mut out = String::with_capacity(text.len());
    let mut token = String::new();
    for c in text.chars().chain(std::iter::once('\0')) {
        if c.is_ascii_alphanumeric() || c == '-' {
            token.push(c);
            continue;
        }
        if !token.is_empty() {
            out.push_str(&if is_identifier(&token) {
                ids.label(&token)
            } else {
                token.clone()
            });
            token.clear();
        }
        if c != '\0' {
            out.push(c);
        }
    }
    out
}

/// One difference between the two servers.
#[derive(Debug)]
pub struct Difference {
    pub scenario: String,
    pub what: String,
}

/// Compares two recordings of the same scenarios, exchange by exchange.
pub fn exchanges(a: &[Exchange], b: &[Exchange], ids_a: &mut Ids, ids_b: &mut Ids) -> Vec<Difference> {
    // Scenario by scenario, so one that stops early on one side doesn't put every later request out of step.
    let mut scenarios: Vec<&str> = Vec::new();
    for e in a.iter().chain(b) {
        if !scenarios.contains(&e.scenario.as_str()) {
            scenarios.push(&e.scenario);
        }
    }
    let mut found = Vec::new();
    for scenario in scenarios {
        let x: Vec<&Exchange> = a.iter().filter(|e| e.scenario == scenario).collect();
        let y: Vec<&Exchange> = b.iter().filter(|e| e.scenario == scenario).collect();
        scenario_exchanges(scenario, &x, &y, ids_a, ids_b, &mut found);
    }
    found
}

fn scenario_exchanges(
    scenario: &str,
    a: &[&Exchange],
    b: &[&Exchange],
    ids_a: &mut Ids,
    ids_b: &mut Ids,
    found: &mut Vec<Difference>,
) {
    let mut note = |what: String| {
        found.push(Difference {
            scenario: scenario.to_owned(),
            what,
        });
    };
    for (x, y) in a.iter().zip(b) {
        let target_a = normalize_text(&x.target, ids_a);
        let target_b = normalize_text(&y.target, ids_b);
        let label = format!("{} {}", x.method, target_a);
        if (x.method.as_str(), &target_a) != (y.method.as_str(), &target_b) {
            note(format!("requests differ: {label} vs {} {target_b}", y.method));
            return;
        }
        if x.status != y.status {
            note(format!("{label}: HTTP {} vs {}", x.status, y.status));
            continue;
        }
        let body_a = x.body.as_ref().map(|v| normalize(v, None, ids_a));
        let body_b = y.body.as_ref().map(|v| normalize(v, None, ids_b));
        if body_a != body_b {
            note(format!(
                "{label}: replies differ at {}",
                first_difference(body_a.as_ref(), body_b.as_ref(), String::new())
            ));
        }
    }
    if a.len() != b.len() {
        note(format!("{} requests vs {}", a.len(), b.len()));
    }
}

/// A JSON pointer to the first place two values differ, with both values.
pub fn first_difference(a: Option<&Value>, b: Option<&Value>, at: String) -> String {
    match (a, b) {
        (Some(Value::Object(x)), Some(Value::Object(y))) => {
            let mut keys: Vec<&String> = x.keys().chain(y.keys()).collect();
            keys.sort();
            keys.dedup();
            for k in keys {
                if x.get(k) != y.get(k) {
                    return first_difference(x.get(k), y.get(k), format!("{at}/{k}"));
                }
            }
            at
        }
        (Some(Value::Array(x)), Some(Value::Array(y))) if x.len() == y.len() => {
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                if p != q {
                    return first_difference(Some(p), Some(q), format!("{at}/{i}"));
                }
            }
            at
        }
        (x, y) => format!(
            "{} ({} vs {})",
            if at.is_empty() { "/" } else { &at },
            short(x),
            short(y)
        ),
    }
}

fn short(value: Option<&Value>) -> String {
    clip(&value.map_or_else(|| "absent".to_owned(), Value::to_string), 80)
}

/// Text cut to about `limit` bytes, for reports.
pub fn clip(text: &str, limit: usize) -> String {
    if text.len() > limit {
        format!("{}...", &text[..text.floor_char_boundary(limit)])
    } else {
        text.to_owned()
    }
}
