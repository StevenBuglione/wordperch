use serde::{Deserialize, Serialize};

pub const QUESTION_GONE: &str = "chapter_question_not_found";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub text: String,
    pub thought: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Passed {
    pub href: String,
    pub start: i64,
    pub end: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsettled {
    pub id: String,
    pub chapter: i64,
    pub text: String,
    pub chosen: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wonder {
    pub chapter: Option<i64>,
    pub unsettled: Vec<Unsettled>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wondered {
    pub chapter: i64,
    pub text: String,
    pub choices: [Choice; 2],
    pub source: Passed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settled {
    pub question: String,
    pub text: String,
    pub source: Passed,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wonders {
    pub asked: Option<Wondered>,
    pub settled: Vec<Settled>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asks {
    pub id: String,
    pub chapter: i64,
    pub text: String,
    pub choices: [String; 2],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComesBack {
    pub id: String,
    pub chapter: i64,
    pub thought: String,
    pub text: String,
    pub said_in: i64,
    pub source: Passed,
    pub quote: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Offered {
    Asks(Asks),
    ComesBack(ComesBack),
}
