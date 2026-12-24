use serde_json::{Map, Value};

use super::string;

const LONGEST: usize = 40;

fn code(message: &Map<String, Value>, field: &str) -> Option<String> {
    let fault = string(message, field)?;
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-' | ':' | '_');
    (!fault.is_empty() && fault.len() <= LONGEST && fault.chars().all(plain)).then_some(fault)
}

pub(super) fn note(message: &Map<String, Value>) {
    if let Some(fault) = code(message, "fault") {
        tracing::warn!(fault, "a phone's microphone stopped during a live talk");
    } else {
        let why = code(message, "why").unwrap_or_else(|| "unsaid".to_owned());
        tracing::info!(why, "the microphone was closed during a live talk");
    }
}

#[cfg(test)]
mod tests;
