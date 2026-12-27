use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum About {
    Fiction,
    Nonfiction,
}

impl About {
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Fiction => "fiction",
            Self::Nonfiction => "nonfiction",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Kind {
    Idea,
    Person,
    Question,
}

impl Kind {
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Idea => "idea",
            Self::Person => "person",
            Self::Question => "question",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Note {
    pub(super) page: String,
    pub(super) title: String,
    pub(super) kind: Kind,
    pub(super) text: String,
    pub(super) replaces: String,
    pub(super) scraps: Vec<String>,
    pub(super) quote: String,
    pub(super) links: Vec<String>,
    #[serde(default)]
    pub(super) cue: String,
    #[serde(default)]
    pub(super) name: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Story {
    pub(super) title: String,
    pub(super) text: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Reply {
    pub(super) question: String,
    pub(super) answer: String,
    pub(super) quote: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Ask {
    pub(super) text: String,
    pub(super) page: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Clash {
    pub(super) older: String,
    pub(super) newer: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Answer {
    pub(super) about: About,
    pub(super) notes: Vec<Note>,
    #[serde(default)]
    pub(super) story: Option<Story>,
    #[serde(default)]
    pub(super) answers: Vec<Reply>,
    #[serde(default)]
    pub(super) ask: Option<Ask>,
    #[serde(default)]
    pub(super) clashes: Vec<Clash>,
    #[serde(default)]
    pub(super) chapter_question: Option<Value>,
    #[serde(default)]
    pub(super) settled: Option<Value>,
    #[serde(default)]
    pub(super) across: Option<Value>,
}

pub(super) fn read(answer: &Value) -> Option<Answer> {
    Answer::deserialize(answer).ok()
}

pub(crate) fn number(name: &str, letter: char) -> Option<usize> {
    let digits = name.trim().strip_prefix(letter)?;
    let plain = !digits.is_empty() && digits.len() <= 4 && digits.bytes().all(|b| b.is_ascii_digit());
    digits.parse::<usize>().ok().filter(|_| plain)?.checked_sub(1)
}
