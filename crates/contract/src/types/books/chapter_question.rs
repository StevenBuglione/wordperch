use serde::{Deserialize, Serialize};

use super::StudySource;
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(
    description = "At most one of the two. Ask for it when the book is opened, not while reading, and never show it beside the catch-up."
)]
#[serde(rename_all = "camelCase")]
pub struct ChapterQuestions {
    #[wire(description = "A new question about a finished chapter. It is offered until it was shown once.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub ask: Option<ChapterQuestion>,
    #[wire(description = "What became of a question the reader answered. It is offered until it was shown once.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub back: Option<ChapterQuestionBack>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ChapterQuestion {
    pub id: String,
    #[wire(minimum = 1)]
    pub chapter: i64,
    pub text: String,
    #[wire(description = "Always two. Neither is right or wrong.")]
    pub choices: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ChapterQuestionBack {
    pub id: String,
    #[wire(minimum = 1, description = "The chapter the question was about.")]
    pub chapter: i64,
    #[wire(
        description = "What the reader thought then, to follow \"After chapter 16\", such as: you believed Wickham."
    )]
    pub thought: String,
    #[wire(description = "What the book says since.")]
    pub text: String,
    #[wire(description = "The passage that says it.")]
    pub quote: StudySource,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChapterQuestionAnswer {
    #[wire(
        optional,
        nullable,
        minimum = 0,
        maximum = 1,
        description = "Which of the two choices. Null takes the answer back."
    )]
    pub choice: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChapterQuestionShown {
    #[wire(format = "uuid", description = "The same ID counts once.")]
    pub operation_id: String,
}

pub(in crate::types) fn register(registry: &mut crate::wire::Registry) {
    registry.include::<ChapterQuestion>();
    registry.include::<ChapterQuestionAnswer>();
    registry.include::<ChapterQuestionBack>();
    registry.include::<ChapterQuestionShown>();
    registry.include::<ChapterQuestions>();
}
