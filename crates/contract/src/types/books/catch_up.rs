use serde::{Deserialize, Serialize};

use super::StudySource;
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct BookCatchUp {
    #[wire(
        description = "The last reading on any device before this request, in seconds since 1970. Counted by the hour and never later than now. Left out for a book that was never read here."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, format = "int64")]
    pub last_read_at: Option<i64>,
    #[wire(minimum = 0)]
    pub minutes_read: i64,
    #[wire(description = "The reader has finished the book before, so nothing else is worked out.")]
    pub again: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub place: Option<CatchUpPlace>,
    pub state: CatchUpState,
    #[wire(description = "From the book and the reader's own notes, without AI.")]
    pub plain: CatchUpPlain,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The name of the chapter plain.lastLines is in, from the book's own table of contents. A chapter without a number has one too."
    )]
    pub last_lines_title: Option<String>,
    #[wire(description = "Written by AI and checked against what the reader has read. Only with state ready.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub told: Option<CatchUpTold>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(
    description = "unasked: nothing kept fits, and asking may write it. making: a second line follows. ready: told is there. none: no AI for this book or reader. failed: nothing usable was written."
)]
pub enum CatchUpState {
    #[serde(rename = "unasked")]
    Unasked,
    #[serde(rename = "making")]
    Making,
    #[serde(rename = "ready")]
    Ready,
    #[serde(rename = "none")]
    None,
    #[serde(rename = "failed")]
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct CatchUpPlace {
    pub href: String,
    #[wire(minimum = 0)]
    pub offset: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 1)]
    pub chapter: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct CatchUpPlain {
    #[wire(description = "The last whole sentences before the reader's place.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub last_lines: Option<StudySource>,
    #[wire(description = "The reader's own highlights nearest their place, at most two.")]
    pub highlights: Vec<StudySource>,
    #[wire(description = "The newest note the reader wrote on what they have read, if any.")]
    pub notes: Vec<CatchUpRemark>,
    #[wire(description = "The last chapters read that have a name of their own, at most five.")]
    pub chapters: Vec<CatchUpChapter>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct CatchUpRemark {
    pub text: String,
    pub from: StudySource,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct CatchUpChapter {
    #[wire(minimum = 1)]
    pub number: i64,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct CatchUpTold {
    #[wire(description = "The headline in one short sentence, for a card.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub short: Option<CatchUpLine>,
    pub now: CatchUpLine,
    #[wire(description = "What the people in the book don't know or haven't settled yet, at most two.")]
    pub open: Vec<CatchUpLine>,
    #[wire(description = "Who is in the last scene, or the ideas needed for the last page, at most three.")]
    pub present: Vec<CatchUpPerson>,
    #[wire(description = "The book explains or argues rather than tells a story.")]
    pub ideas: bool,
    #[wire(description = "How it came to this, in the book's order, at most six steps.")]
    pub path: Vec<CatchUpLine>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct CatchUpLine {
    pub text: String,
    #[wire(description = "One to three passages. The first says it best.")]
    pub from: Vec<StudySource>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct CatchUpPerson {
    pub name: String,
    pub text: String,
    pub from: Vec<StudySource>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CatchUpAsk {
    #[wire(format = "uuid", description = "The same ID never asks an AI twice.")]
    pub operation_id: String,
}

pub(in crate::types) fn register(registry: &mut crate::wire::Registry) {
    registry.include::<BookCatchUp>();
    registry.include::<CatchUpAsk>();
    registry.include::<CatchUpChapter>();
    registry.include::<CatchUpLine>();
    registry.include::<CatchUpPerson>();
    registry.include::<CatchUpPlace>();
    registry.include::<CatchUpPlain>();
    registry.include::<CatchUpRemark>();
    registry.include::<CatchUpState>();
    registry.include::<CatchUpTold>();
}
