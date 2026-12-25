use serde::{Deserialize, Serialize};

use crate::wire::{Registry, Wire};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum TidyAbout {
    Author,
    Series,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum TidyCertainty {
    Spelling,
    Likely,
    Guess,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum TidyReasonKind {
    Spelling,
    Shortened,
    Turned,
    Name,
    Author,
    Fills,
    Source,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TidyReason {
    #[wire(
        description = "Why they look like one: only the spelling differs, a name is shortened, first and last name are turned around, the name is the same, the author is the same, one has the number the other lacks, or an outside source knows both as one."
    )]
    pub kind: TidyReasonKind,
    #[wire(
        optional,
        description = "The number that is missing in one and there in the other. Only with the kind fills."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<i64>,
    #[wire(
        optional,
        description = "The outside source, as people know it. Only with the kind source."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TidySide {
    #[wire(description = "The author or series to open.")]
    pub id: String,
    pub name: String,
    #[wire(minimum = 0)]
    pub books: i64,
    #[wire(description = "Up to three of its books, for their covers. The first ones by number in a series.")]
    pub covers: Vec<String>,
    #[wire(description = "The titles of the books in covers, in the same order.")]
    pub titles: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TidySuggestion {
    #[wire(description = "Names this suggestion while its sides stay the same.")]
    pub id: String,
    pub about: TidyAbout,
    #[wire(
        description = "With spelling, only the way the name is written differs. Those can be joined together. A guess needs a closer look."
    )]
    pub certainty: TidyCertainty,
    #[wire(description = "Two or more that look like one.")]
    pub sides: Vec<TidySide>,
    #[wire(description = "The id of the side whose name is kept unless another is chosen.")]
    pub stays: String,
    pub why: Vec<TidyReason>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum TidyOutcome {
    Joined,
    Apart,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TidyStep {
    pub id: String,
    pub about: TidyAbout,
    pub outcome: TidyOutcome,
    #[wire(description = "The name that was kept. With apart, the name that would have been.")]
    pub name: String,
    #[wire(description = "Every name it was about, that one included.")]
    pub names: Vec<String>,
    #[wire(
        minimum = 0,
        description = "How many books are shown under the kept name now. 0 with apart."
    )]
    pub books: i64,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminTidy {
    #[wire(description = "The surest first, and at most 200.")]
    pub suggestions: Vec<TidySuggestion>,
    #[wire(description = "What was decided, the latest first, and at most 100. Each can be undone.")]
    pub done: Vec<TidyStep>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TidyChoice {
    pub id: String,
    #[wire(optional, description = "The id of the side whose name is kept.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stays: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TidyJoin {
    #[wire(description = "The suggestions to follow. Each is a step of its own that can be undone.")]
    pub suggestions: Vec<TidyChoice>,
}

pub(super) fn register(registry: &mut Registry) {
    registry.include::<AdminTidy>();
    registry.include::<TidyAbout>();
    registry.include::<TidyCertainty>();
    registry.include::<TidyChoice>();
    registry.include::<TidyJoin>();
    registry.include::<TidyOutcome>();
    registry.include::<TidyReason>();
    registry.include::<TidyReasonKind>();
    registry.include::<TidySide>();
    registry.include::<TidyStep>();
    registry.include::<TidySuggestion>();
}
