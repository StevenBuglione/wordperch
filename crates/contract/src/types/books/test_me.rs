use serde::{Deserialize, Serialize};

use super::{CatchUpLine, StudySource};
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct TestRound {
    #[wire(
        description = "Made from the edition, the reader's place and what is written about it. It stays the same until one of them changes."
    )]
    pub round: String,
    #[wire(description = "Every numbered chapter up to the reader's place.")]
    pub chapters: Vec<TestChapter>,
    #[wire(
        description = "At most four, words last. Empty when there are fewer than two good ones; then nothing is offered."
    )]
    pub questions: Vec<TestQuestion>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct TestChapter {
    #[wire(minimum = 1)]
    pub number: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub title: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(
    description = "order: put the choices in the order the book tells them. voice: who says the lit words. place: which chapter the lit words are from. words: answer in your own words."
)]
pub enum TestKind {
    #[serde(rename = "order")]
    Order,
    #[serde(rename = "voice")]
    Voice,
    #[serde(rename = "place")]
    Place,
    #[serde(rename = "words")]
    Words,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct TestQuestion {
    pub id: String,
    pub kind: TestKind,
    #[wire(description = "Three or four for order, mixed, and three for voice. Empty for place and words.")]
    pub choices: Vec<TestChoice>,
    #[wire(
        description = "The ids of the right choices: all of them in the right order for order, one for voice. For place the right chapter is in from."
    )]
    pub answer: Vec<String>,
    #[wire(description = "The passage that shows the answer.")]
    pub from: StudySource,
    #[wire(description = "The words asked about, without their quotation marks. Always there for voice and place.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub lit: Option<TestSpan>,
    #[wire(description = "Only for words: the question written with the catch-up.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub prompt: Option<String>,
    #[wire(description = "Only for words without a prompt: the chapter to tell about.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 1)]
    pub chapter: Option<i64>,
    #[wire(description = "Only for words: an answer can be sent and is judged.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub judged: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct TestChoice {
    pub id: String,
    pub text: String,
    #[wire(description = "Only for order: the chapter it is from.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 1)]
    pub chapter: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(description = "UTF-16 positions inside the quote of from.")]
#[serde(rename_all = "camelCase")]
pub struct TestSpan {
    #[wire(minimum = 0)]
    pub start: i64,
    #[wire(minimum = 1)]
    pub end: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TestJudge {
    #[wire(format = "uuid", description = "The same ID never asks an AI twice.")]
    pub operation_id: String,
    pub round: String,
    pub question: String,
    #[wire(max_length = 2000)]
    pub said: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(
    description = "making: a second line follows. ready: covered and left are there. none: no AI for this book or reader, or the round is over. failed: nothing usable was written."
)]
pub enum TestJudging {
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
pub struct TestJudged {
    pub state: TestJudging,
    #[wire(description = "Only with state ready: the points the answer has.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub covered: Option<Vec<CatchUpLine>>,
    #[wire(description = "Only with state ready: the points it left out.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub left: Option<Vec<CatchUpLine>>,
}

pub(in crate::types) fn register(registry: &mut crate::wire::Registry) {
    registry.include::<TestChapter>();
    registry.include::<TestChoice>();
    registry.include::<TestJudge>();
    registry.include::<TestJudged>();
    registry.include::<TestJudging>();
    registry.include::<TestKind>();
    registry.include::<TestQuestion>();
    registry.include::<TestRound>();
    registry.include::<TestSpan>();
}
