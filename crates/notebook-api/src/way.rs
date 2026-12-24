use serde::{Deserialize, Serialize};
use wordperch_contract::types::NoteAuthor;

use crate::{KnownPage, Place, Reading};

pub const PLAIN: &str = "plain";
pub const LAYOUTS: [&str; 3] = [PLAIN, "questions", "cards"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Eyes {
    Reader,
    Agent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleWish {
    pub id: Option<String>,
    pub words: String,
    pub book: Option<String>,
    pub by: NoteAuthor,
    pub instead_of: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptRule {
    pub id: String,
    pub words: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Goal {
    Rule(String),
    Layout(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Trying {
    pub operation: String,
    pub book: String,
    pub title: String,
    pub place: Place,
    pub page: KnownPage,
    pub goal: Goal,
    pub layout: String,
    pub rule: Option<KeptRule>,
    pub rules: Vec<KeptRule>,
    pub reading: Reading,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reworked {
    pub block: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cue: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keeper<'a> {
    Reader,
    Talk { turn: &'a str },
    Chat { turn: &'a str },
}
