use serde::{Deserialize, Serialize};

use super::protocol::Protocol;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HarnessSpec {
    pub program: String,
    pub protocol: Protocol,
}

fn named(name: &str) -> bool {
    (1..=40).contains(&name.len())
        && name.starts_with(|first: char| first.is_ascii_lowercase())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

impl HarnessSpec {
    pub fn problems(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .protocol
            .problems()
            .iter()
            .map(|why| format!("harness.{why}"))
            .collect();
        if !named(&self.program) {
            out.push("harness.program must be a short lowercase name, such as opencode".into());
        }
        out
    }
}
