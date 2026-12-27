use serde::{Deserialize, Serialize};

pub const STATE_FORMAT: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Update,
    Back,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Asked,
    Preparing,
    Trying,
    BackingUp,
    Restarting,
    Checking,
    Done,
    WentBack,
    Refused,
}

impl Phase {
    pub const fn ended(self) -> bool {
        matches!(self, Self::Done | Self::WentBack | Self::Refused)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fault {
    pub code: String,
    pub cause: String,
    pub needs_person: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    pub release: String,
    pub version: String,
    pub whats_new: Vec<String>,
    pub failed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Back {
    pub release: String,
    pub version: String,
    pub since: i64,
    pub keeps_writing: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub request: Option<String>,
    pub kind: Kind,
    pub version: String,
    pub phase: Phase,
    pub percent: u8,
    pub automatic: bool,
    pub at: i64,
    pub problem: Option<Fault>,
    #[serde(default)]
    pub returned: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct State {
    pub format: u32,
    pub source: bool,
    pub looked_at: Option<i64>,
    pub offer: Option<Offer>,
    pub whats_new: Vec<String>,
    pub back: Option<Back>,
    pub change: Option<Change>,
}

impl State {
    pub fn read(text: &[u8]) -> Option<Self> {
        serde_json::from_slice::<Self>(text)
            .ok()
            .filter(|state| state.format == STATE_FORMAT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_newer_managers_additions_are_ignored_and_a_newer_format_is_not_read() {
        let more = br#"{"format":1,"source":true,"looksPretty":true}"#;
        assert!(State::read(more).unwrap().source);
        assert_eq!(State::read(br#"{"format":2,"source":true}"#), None);
        assert_eq!(State::read(b"{"), None);
    }
}
