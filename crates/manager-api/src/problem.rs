use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::answer::{KeptWrites, Release};
use crate::code::Code;
use crate::step::Step;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Details {
    pub step: Option<Step>,
    pub running: Option<Release>,
    pub kept: Option<KeptWrites>,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    pub code: Code,
    pub message: String,
    pub cause: String,
    pub fix: Option<String>,
    pub safe_to_retry: bool,
    pub needs_person: bool,
    pub details: Box<Details>,
}

impl Problem {
    pub fn new(code: Code, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            cause: code.cause().to_owned(),
            fix: code.fix().map(str::to_owned),
            safe_to_retry: code.safe_to_retry(),
            needs_person: code.needs_person(),
            details: Box::default(),
        }
    }

    #[must_use]
    pub fn fixed_by(mut self, command: impl Into<String>) -> Self {
        self.fix = Some(command.into());
        self
    }

    #[must_use]
    pub fn because(mut self, cause: impl Into<String>) -> Self {
        self.cause = cause.into();
        self
    }

    #[must_use]
    pub fn at(mut self, step: Step) -> Self {
        self.details.step = Some(step);
        self
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for Problem {}
