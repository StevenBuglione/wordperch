use std::sync::{Arc, LazyLock};
use std::time::Duration;

use regex::Regex;
use serde_json::Value;
use wordperch_core::utf16;

use super::turns::{TURN_SECONDS, ToolFn, Turn as ToolTurn};
use super::{Failure, Problem};
use crate::gate::Usage;

pub const KNOWN: &str = "What the reader's chats about this book already settled";
pub const NOTES: &str = "What the reader's own notes say about it";
const AFTER_THE_TURN: u64 = 15;

pub type TextFn = Arc<dyn Fn(&str) + Send + Sync>;
pub type ReasoningFn = Arc<dyn Fn(&str, bool) + Send + Sync>;
pub type ProgressFn = Arc<dyn Fn(&Draft) + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudySpec {
    pub mode: String,
    pub count: i32,
    pub lens: Option<String>,
    pub depth: Option<String>,
    pub focus: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub by_reader: bool,
    pub model: Option<String>,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct Aloud {
    pub guide: String,
    pub tools: Arc<dyn wordperch_voice_api::LiveTools>,
}

impl PartialEq for Aloud {
    fn eq(&self, other: &Self) -> bool {
        self.guide == other.guide && Arc::ptr_eq(&self.tools, &other.tools)
    }
}

impl Eq for Aloud {}

#[derive(Debug, Clone)]
pub struct Drawing(pub Arc<dyn wordperch_voice_api::LiveTools>);

impl PartialEq for Drawing {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Drawing {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    pub name: &'static str,
    pub instructions: String,
    pub prompt: String,
    pub schema: Value,
    pub extras: &'static [&'static str],
    pub budget: i64,
}

#[derive(Clone)]
pub struct TaskRequest {
    pub reader: String,
    pub task: String,
    pub passages: Vec<String>,
    pub language: String,
    pub model: Option<String>,
    pub locator: Option<String>,
    pub question: Option<String>,
    pub earlier: Vec<Turn>,
    pub left_out: usize,
    pub about: Option<String>,
    pub several: bool,
    pub known: Option<String>,
    pub notes: Option<String>,
    pub book: Option<String>,
    pub thread: Option<String>,
    pub turn: String,
    pub tools: Vec<String>,
    pub subject: Option<String>,
    pub word: Option<String>,
    pub translate_to: Option<String>,
    pub study: Option<StudySpec>,
    pub written: Option<Written>,
    pub max_cost: Option<i64>,
    pub prose: bool,
    pub aloud: Option<Aloud>,
    pub drawing: Option<Drawing>,
    pub on_reference: TextFn,
    pub on_text: TextFn,
    pub on_reasoning: ReasoningFn,
    pub on_tool: ToolFn,
    pub progress: Option<ProgressFn>,
}

impl std::fmt::Debug for TaskRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "TaskRequest({})", self.task)
    }
}

impl TaskRequest {
    pub fn new(reader: &str, task: &str, passages: Vec<String>) -> Self {
        Self {
            reader: reader.to_owned(),
            task: task.to_owned(),
            passages,
            language: "en".to_owned(),
            model: None,
            locator: None,
            question: None,
            earlier: Vec::new(),
            left_out: 0,
            about: None,
            several: false,
            known: None,
            notes: None,
            book: None,
            thread: None,
            turn: String::new(),
            tools: Vec::new(),
            subject: None,
            word: None,
            translate_to: None,
            study: None,
            written: None,
            max_cost: None,
            prose: false,
            aloud: None,
            drawing: None,
            on_reference: Arc::new(|_| {}),
            on_text: Arc::new(|_| {}),
            on_reasoning: Arc::new(|_, _| {}),
            on_tool: Arc::new(|_| {}),
            progress: None,
        }
    }

    pub fn patience(&self, own: Duration) -> Duration {
        if self.thread.is_some() {
            own.max(Duration::from_secs(TURN_SECONDS + AFTER_THE_TURN))
        } else {
            own
        }
    }

    pub fn turn(&self) -> ToolTurn {
        ToolTurn {
            reader: self.reader.clone(),
            book: self.book.clone(),
            thread: self.thread.clone(),
            id: self.turn.clone(),
            live: self.aloud.as_ref().map(|aloud| Arc::clone(&aloud.tools)),
            drawing: self.drawing.as_ref().map(|drawing| Arc::clone(&drawing.0)),
            passage: None,
            spoken: false,
            bare: self.written.is_some(),
            result_bytes: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Citation {
    pub passage: i64,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudyItem {
    pub passage: i64,
    pub kind: String,
    pub point: String,
    pub prompt: String,
    pub quote: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnswerForm {
    SummarySources,
    TrailSummary,
    Recall,
    Compare,
    TrailPractice,
    SourcesPractice,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Draft {
    Explanation {
        meaning: String,
        evidence: String,
    },
    Question {
        question: String,
        quote: String,
    },
    Summary {
        summary: String,
        quote: String,
    },
    Answer {
        title: String,
        subtitle: String,
        facts: Vec<String>,
        because: String,
        citations: Vec<Citation>,
        follow_ups: Vec<String>,
        form: Option<AnswerForm>,
    },
    Entity {
        name: String,
        role: String,
        description: String,
        facts: Vec<String>,
        citations: Vec<Citation>,
    },
    Definition {
        part_of_speech: String,
        definition: String,
        translation: String,
        sentence: String,
    },
    StudySet(Vec<StudyItem>),
    Data(Value),
    Prose {
        text: String,
        reasoning: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskResult {
    pub draft: Draft,
    pub usage: Usage,
}

pub static MARKER: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"\[([0-9]{1,3})]").ok());
static SPACED_MARKER: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"([ \t\n\x0B\x0C\r]*)\[([0-9]{1,3})]").ok());

fn ungrounded() -> Failure {
    Failure::with(Problem::Failed, "ungrounded")
}

pub fn check(request: &TaskRequest, draft: Draft) -> Result<Draft, Failure> {
    let passages = &request.passages;
    let quoted = |text: &str| !utf16::is_blank(text) && passages.iter().any(|p| p.contains(text));
    let in_range = |index: i64| usize::try_from(index).is_ok_and(|i| i < passages.len());
    let cited = |list: Vec<Citation>| -> Vec<Citation> {
        list.into_iter()
            .filter(|c| in_range(c.passage) && !utf16::is_blank(&c.label))
            .collect()
    };
    match draft {
        Draft::Explanation { meaning, evidence } if quoted(&evidence) && !utf16::is_blank(&meaning) => {
            Ok(Draft::Explanation { meaning, evidence })
        }
        Draft::Question { question, quote } if quoted(&quote) && !utf16::is_blank(&question) => {
            Ok(Draft::Question { question, quote })
        }
        Draft::Summary { summary, quote } if quoted(&quote) && !utf16::is_blank(&summary) => {
            Ok(Draft::Summary { summary, quote })
        }
        Draft::Explanation { .. } | Draft::Question { .. } | Draft::Summary { .. } => Err(ungrounded()),
        Draft::Answer { title, .. } | Draft::Entity { name: title, .. } if utf16::is_blank(&title) => Err(ungrounded()),
        Draft::Answer {
            title,
            subtitle,
            facts,
            because,
            citations,
            follow_ups,
            form,
        } => Ok(Draft::Answer {
            title,
            subtitle,
            facts,
            because,
            citations: cited(citations),
            follow_ups,
            form,
        }),
        Draft::Entity {
            name,
            role,
            description,
            facts,
            citations,
        } => Ok(Draft::Entity {
            name,
            role,
            description,
            facts,
            citations: cited(citations),
        }),
        Draft::Definition { .. } | Draft::Data(_) => Ok(draft),
        Draft::Prose { text, reasoning } => prose(passages.len(), &text, &reasoning),
        Draft::StudySet(items) => Ok(Draft::StudySet(
            items
                .into_iter()
                .filter(|item| in_range(item.passage))
                .map(|item| study_item(passages, item))
                .collect(),
        )),
    }
}

fn prose(count: usize, text: &str, reasoning: &str) -> Result<Draft, Failure> {
    if count == 0 {
        let text = utf16::trim(text);
        return if utf16::is_blank(text) {
            Err(ungrounded())
        } else {
            Ok(Draft::Prose {
                text: text.to_owned(),
                reasoning: utf16::trim(reasoning).to_owned(),
            })
        };
    }
    let named = |m: &str| m.parse::<usize>().is_ok_and(|n| (1..=count).contains(&n));
    let kept = SPACED_MARKER
        .as_ref()
        .map_or(std::borrow::Cow::Borrowed(text), |marker| {
            marker.replace_all(
                text,
                |c: &regex::Captures<'_>| {
                    if named(&c[2]) { c[0].to_owned() } else { String::new() }
                },
            )
        });
    let kept = utf16::trim(&kept);
    if utf16::is_blank(kept) {
        return Err(ungrounded());
    }
    Ok(Draft::Prose {
        text: kept.to_owned(),
        reasoning: utf16::trim(reasoning).to_owned(),
    })
}

fn study_item(passages: &[String], item: StudyItem) -> StudyItem {
    let Some(passage) = usize::try_from(item.passage).ok().and_then(|i| passages.get(i)) else {
        return item;
    };
    let quote = utf16::trim(&item.quote);
    let kept = !quote.is_empty() && passage.to_lowercase().contains(&quote.to_lowercase());
    if kept || item.quote.is_empty() {
        item
    } else {
        StudyItem {
            quote: String::new(),
            ..item
        }
    }
}
