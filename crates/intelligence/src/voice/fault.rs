use serde_json::{Map, Value};

use super::string;

const LONGEST: usize = 40;

fn code(message: &Map<String, Value>) -> Option<String> {
    let fault = string(message, "fault")?;
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-' | ':');
    (!fault.is_empty() && fault.len() <= LONGEST && fault.chars().all(plain)).then_some(fault)
}

pub(super) fn note(message: &Map<String, Value>) {
    if let Some(fault) = code(message) {
        tracing::warn!(fault, "a phone's microphone stopped during a live talk");
    }
}

#[cfg(test)]
mod tests;
