use serde::Deserialize;
use serde_json::Value;

use crate::tidy::About;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum ThingKind {
    Person,
    Place,
    Thing,
    Idea,
}

impl ThingKind {
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Place => "place",
            Self::Thing => "thing",
            Self::Idea => "idea",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Said {
    pub(super) text: String,
    pub(super) from: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Moment {
    pub(super) text: String,
    pub(super) from: Vec<String>,
    pub(super) ends: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Thing {
    pub(super) name: String,
    pub(super) kind: ThingKind,
    pub(super) moments: Vec<Moment>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Tie {
    pub(super) one: String,
    pub(super) other: String,
    pub(super) moments: Vec<Moment>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Wondered {
    pub(super) question: Said,
    pub(super) answer: Said,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Changed {
    pub(super) about: String,
    pub(super) before: Said,
    pub(super) after: Said,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Meets {
    pub(super) text: String,
    pub(super) from: Vec<String>,
    pub(super) other: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Answer {
    pub(super) about: About,
    pub(super) made: Vec<Said>,
    pub(super) things: Vec<Thing>,
    pub(super) ties: Vec<Tie>,
    pub(super) wondered: Vec<Wondered>,
    pub(super) changed: Vec<Changed>,
    pub(super) meets: Vec<Meets>,
}

pub(super) fn read(answer: &Value) -> Option<Answer> {
    Answer::deserialize(answer).ok()
}
