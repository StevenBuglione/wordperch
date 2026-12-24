use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Install,
    Update,
    Rollback,
    Setup,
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
    Address,
    Books,
    Person,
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
            Self::Address => "Setting the address",
            Self::Books => "Finding your books",
            Self::Person => "Waiting for you",
            Self::Done => "Done",
        }
    }

    const fn share(self, kind: Kind) -> u8 {
        match (kind, self) {
            (_, Self::Done) => 100,
            (Kind::Setup | Kind::Install, Self::Check) => 5,
            (Kind::Setup | Kind::Install, Self::Unpack) => 15,
            (Kind::Setup, Self::Start) => 45,
            (_, Self::Check) => 0,
            (_, Self::Unpack) => 10,
            (_, Self::Rehearse) => 25,
            (_, Self::Stop) => 50,
            (_, Self::Backup) => 55,
            (_, Self::Switch | Self::Undo) => 65,
            (_, Self::Start | Self::GoBack | Self::Address) => 70,
            (_, Self::Ready | Self::Books) => 80,
            (_, Self::Keep | Self::Person) => 95,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub kind: Kind,
    pub step: Step,
    #[schemars(range(max = 100), description = "About how far along it is, from 0 to 100.")]
    pub percent: u8,
    pub message: String,
}

impl Progress {
    pub fn of(kind: Kind, step: Step) -> Self {
        Self {
            kind,
            step,
            percent: step.share(kind),
            message: step.words().to_owned(),
        }
    }
}
