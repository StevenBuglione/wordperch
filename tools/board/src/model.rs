use clap::ValueEnum;
use serde::{Deserialize, Serialize};

macro_rules! choices {
    ($name:ident { $($variant:ident => $label:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, ValueEnum, Serialize, Deserialize)]
        pub(crate) enum $name {
            $(#[serde(rename = $label)] $variant),+
        }

        impl $name {
            pub(crate) const fn label(self) -> &'static str {
                match self {
                    $(Self::$variant => $label),+
                }
            }

            pub(crate) fn named(label: &str) -> Option<Self> {
                match label {
                    $($label => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

choices!(Status {
    Backlog => "Backlog",
    Ready => "Ready",
    InProgress => "In progress",
    Blocked => "Blocked",
    InReview => "In review",
    Done => "Done",
});
choices!(Priority { P0 => "P0", P1 => "P1", P2 => "P2", P3 => "P3" });
choices!(Horizon { Now => "Now", Next => "Next", Later => "Later", Conditional => "Conditional" });
choices!(Area {
    Reader => "Reader",
    Library => "Library",
    Accounts => "Accounts",
    Study => "Study",
    Voice => "Voice",
    Providers => "Providers",
    Devices => "Devices",
    Recovery => "Recovery",
    Release => "Release",
});

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Link {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) id: Option<String>,
    pub(crate) number: u64,
    pub(crate) title: String,
    pub(crate) open: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Tally {
    pub(crate) done: u64,
    pub(crate) total: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Card {
    pub(crate) id: String,
    pub(crate) number: u64,
    pub(crate) title: String,
    pub(crate) body: String,
    pub(crate) open: bool,
    pub(crate) updated: String,
    pub(crate) author: String,
    pub(crate) outside: bool,
    pub(crate) labels: Vec<String>,
    pub(crate) assignees: Vec<String>,
    pub(crate) milestone: Option<String>,
    pub(crate) parent: Option<Link>,
    pub(crate) children: Tally,
    pub(crate) blocked_by: Vec<Link>,
    pub(crate) blocking: Vec<Link>,
    pub(crate) item: Option<String>,
    pub(crate) status: Option<Status>,
    pub(crate) priority: Option<Priority>,
    pub(crate) horizon: Option<Horizon>,
    pub(crate) area: Option<Area>,
}

impl Card {
    pub(crate) fn waits_for(&self) -> Vec<u64> {
        self.blocked_by.iter().filter(|l| l.open).map(|l| l.number).collect()
    }

    pub(crate) fn is_objective(&self) -> bool {
        self.labels.iter().any(|l| l == "objective")
    }

    pub(crate) fn rank(&self) -> (u8, u8, u64) {
        let horizon = match self.horizon {
            Some(Horizon::Now) => 0,
            Some(Horizon::Next) => 1,
            Some(Horizon::Later) => 2,
            Some(Horizon::Conditional) => 3,
            None => 4,
        };
        let priority = match self.priority {
            Some(Priority::P0) => 0,
            Some(Priority::P1) => 1,
            Some(Priority::P2) => 2,
            Some(Priority::P3) => 3,
            None => 4,
        };
        if priority == 0 {
            (0, 0, self.number)
        } else {
            (horizon + 1, priority, self.number)
        }
    }
}
