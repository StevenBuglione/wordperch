use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Install,
    Update,
    Rollback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Step {
    Check,
    Unpack,
    Rehearse,
    Stop,
    Backup,
    Switch,
    Start,
    Ready,
    Keep,
    Undo,
    GoBack,
    Done,
}

impl Step {
    pub const UPDATE: [Self; 9] = [
        Self::Check,
        Self::Unpack,
        Self::Rehearse,
        Self::Stop,
        Self::Backup,
        Self::Switch,
        Self::Start,
        Self::Ready,
        Self::Keep,
    ];

    pub const fn words(self) -> &'static str {
        match self {
            Self::Check => "Checking the bundle",
            Self::Unpack => "Unpacking it",
            Self::Rehearse => "Trying the new version on a copy of your data",
            Self::Stop => "Stopping the server",
            Self::Backup => "Backing up your data",
            Self::Switch => "Switching versions",
            Self::Start => "Starting the server",
            Self::Ready => "Checking that it is ready",
            Self::Keep => "Finishing",
            Self::Undo => "Undoing the update",
            Self::GoBack => "Going back to the version before",
            Self::Done => "Done",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub kind: Kind,
    pub step: Step,
    pub message: String,
}

impl Progress {
    pub fn of(kind: Kind, step: Step) -> Self {
        Self {
            kind,
            step,
            message: step.words().to_owned(),
        }
    }
}
