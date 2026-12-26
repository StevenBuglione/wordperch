use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{sync_folder, write_private};

pub const STATUS_FILE: &str = "restore.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Preparing,
    Restarting,
    Done,
    Failed,
}

impl Phase {
    pub const fn ended(self) -> bool {
        matches!(self, Self::Done | Self::Failed)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Preparing => "preparing",
            Self::Restarting => "restarting",
            Self::Done => "done",
            Self::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Effects {
    pub access_kept: bool,
    #[serde(default)]
    pub tvs_signed_out: usize,
    pub passwords: Option<Vec<String>>,
    pub passkeys: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Status {
    pub backup: String,
    #[serde(rename = "state")]
    pub phase: Phase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effects: Option<Effects>,
}

impl Status {
    pub fn new(backup: String, phase: Phase, reason: Option<&str>) -> Self {
        Self {
            backup,
            phase,
            reason: reason.map(str::to_owned),
            at: crate::now(),
            effects: None,
        }
    }
}

pub fn status(state: &Path) -> Option<Status> {
    serde_json::from_slice(&fs::read(state.join(STATUS_FILE)).ok()?).ok()
}

pub fn record(state: &Path, status: &Status) -> io::Result<()> {
    let partial = state.join(format!("{STATUS_FILE}.partial"));
    write_private(&partial, &serde_json::to_vec(status)?)?;
    fs::rename(&partial, state.join(STATUS_FILE))?;
    sync_folder(state)
}
