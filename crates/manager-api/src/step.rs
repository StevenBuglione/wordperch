use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use wordperch_address_api::Phase;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Install,
    Update,
    Rollback,
    Setup,
    Takeover,
    GiveBack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Step {
    Check,
    Unpack,
    Copy,
    Rehearse,
    Stop,
    Backup,
    Switch,
    Start,
    Ready,
    Compare,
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

    pub const TAKEOVER: [Self; 11] = [
        Self::Check,
        Self::Unpack,
        Self::Copy,
        Self::Rehearse,
        Self::Stop,
        Self::Backup,
        Self::Switch,
        Self::Start,
        Self::Ready,
        Self::Compare,
        Self::Keep,
    ];

    pub const fn words(self) -> &'static str {
        match self {
            Self::Check => "Checking the bundle",
            Self::Unpack => "Unpacking it",
            Self::Copy => "Copying your data while the server runs",
            Self::Rehearse => "Trying the new version on a copy of your data",
            Self::Stop => "Stopping the server",
            Self::Backup => "Backing up your data",
            Self::Switch => "Switching versions",
            Self::Start => "Starting the server",
            Self::Ready => "Checking that it is ready",
            Self::Compare => "Checking that nothing is missing",
            Self::Keep => "Finishing",
            Self::Undo => "Undoing the change",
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
            (Kind::Setup | Kind::Install, Self::Unpack) | (_, Self::Copy) => 15,
            (Kind::Setup, Self::Start) => 45,
            (_, Self::Check) => 0,
            (_, Self::Unpack) => 10,
            (_, Self::Rehearse) => 25,
            (_, Self::Stop) => 50,
            (_, Self::Backup) => 55,
            (_, Self::Switch | Self::Undo) => 65,
            (_, Self::Start | Self::GoBack | Self::Address) => 70,
            (_, Self::Ready | Self::Books) => 80,
            (_, Self::Compare) => 90,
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

const SECURING_FROM: u8 = 50;

impl Progress {
    pub fn of(kind: Kind, step: Step) -> Self {
        Self {
            kind,
            step,
            percent: step.share(kind),
            message: step.words().to_owned(),
        }
    }

    pub fn securing(phase: Phase) -> Self {
        let message = match phase {
            Phase::Off | Phase::Starting | Phase::Trouble => "Reaching Tailscale",
            Phase::SignIn => "Waiting for you to sign in to Tailscale",
            Phase::Approve | Phase::ApprovePublic => "Waiting for you to allow it in Tailscale",
            Phase::Certificate => "Getting a certificate, which can take a few minutes",
            Phase::Checking => "Checking the address",
            Phase::Ready => "The secure address is ready",
        };
        Self {
            kind: Kind::Setup,
            step: Step::Address,
            percent: SECURING_FROM + phase.percent().unwrap_or(0) / 4,
            message: message.to_owned(),
        }
    }
}
