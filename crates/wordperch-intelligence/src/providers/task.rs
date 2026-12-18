//! One task for one reader and the draft a provider makes of it (Kotlin `TaskRequest`, `Draft`, `TaskResult` and
//! `Grounding` in `plugins/api/…/Intelligence.kt`). Core checks every draft against the passages it sent
//! ([`check`]) before anything reaches a reader.

use std::sync::{Arc, LazyLock};

use regex::Regex;
use wordperch_domain::kotlin;

use super::{Failure, Problem};
use crate::gate::Usage;

/// A callback with a piece of text.
pub type TextFn = Arc<dyn Fn(&str) + Send + Sync>;
/// A piece of the model's reasoning, and whether it is a summary.
pub type ReasoningFn = Arc<dyn Fn(&str, bool) + Send + Sync>;
/// A partial study set a provider drafted, before its last.
pub type ProgressFn = Arc<dyn Fn(&Draft) + Send + Sync>;

/// A study set's request: which mode, how many, and Explain's lens or a recap's depth (Kotlin `StudySpec`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudySpec {
    /// `recap`, `quiz` or `explain`.
    pub mode: String,
    /// Quiz: how many questions, 1 to 12.
    pub count: i32,
    pub lens: Option<String>,
    pub depth: Option<String>,
    /// Quiz: skills the reader found hard.
    pub focus: Vec<String>,
}

/// One task for one reader (Kotlin `TaskRequest`). The passages are already fenced and approved.
#[derive(Clone)]
pub struct TaskRequest {
    pub reader: String,
    pub task: String,
    pub passages: Vec<String>,
    pub language: String,
    /// The provider's model the reader picked, or `None` for its default.
    pub model: Option<String>,
    pub locator: Option<String>,
    pub question: Option<String>,
    pub previous: Option<String>,
    pub subject: Option<String>,
    pub word: Option<String>,
    pub translate_to: Option<String>,
    pub study: Option<StudySpec>,
    /// The most this request may cost, in millionths of a dollar.
    pub max_cost: Option<i64>,
    /// Ask in prose.
    pub prose: bool,
    pub on_reference: TextFn,
    pub on_text: TextFn,
    pub on_reasoning: ReasoningFn,
    pub progress: Option<ProgressFn>,
}

impl std::fmt::Debug for TaskRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "TaskRequest({})", self.task)
    }
}

impl TaskRequest {
    /// A plain request: `task` over `passages`, in English, nothing else set.
    pub fn new(reader: &str, task: &str, passages: Vec<String>) -> Self {
        Self {
            reader: reader.to_owned(),
            task: task.to_owned(),
            passages,
            language: "en".to_owned(),
            model: None,
            locator: None,
            question: None,
            previous: None,
            subject: None,
            word: None,
            translate_to: None,
            study: None,
            max_cost: None,
            prose: false,
            on_reference: Arc::new(|_| {}),
            on_text: Arc::new(|_| {}),
            on_reasoning: Arc::new(|_, _| {}),
            progress: None,
        }
    }
}

/// A pointer to one passage, by index, with a short label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Citation {
    pub passage: i64,
    pub label: String,
}

/// One study item from one passage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudyItem {
    pub passage: i64,
    pub kind: String,
    pub point: String,
    pub prompt: String,
    pub quote: String,
}

/// The layouts an answer may ask for (`AnswerForm`), in Kotlin's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnswerForm {
    SummarySources,
    TrailSummary,
    Recall,
    Compare,
    TrailPractice,
    SourcesPractice,
}

/// A draft core still checks (Kotlin `Draft`).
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
    Prose {
        text: String,
        reasoning: String,
    },
}

/// A provider's draft and what the request cost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskResult {
    pub draft: Draft,
    pub usage: Usage,
}

/// A prose answer's marker for one passage, numbered from 1: `[2]`.
#[allow(clippy::expect_used, reason = "fixed pattern")]
pub static MARKER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[([0-9]{1,3})]").expect("pattern"));
#[allow(clippy::expect_used, reason = "fixed pattern")]
static SPACED_MARKER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"([ \t\n\x0B\x0C\r]*)\[([0-9]{1,3})]").expect("pattern"));

fn ungrounded() -> Failure {
    Failure::with(Problem::Failed, "ungrounded")
}

/// `draft` with what can't be grounded removed, or [`Problem::Failed`] (Kotlin `Grounding.check`).
pub fn check(request: &TaskRequest, draft: Draft) -> Result<Draft, Failure> {
    let passages = &request.passages;
    let quoted = |text: &str| !kotlin::is_blank(text) && passages.iter().any(|p| p.contains(text));
    let in_range = |index: i64| usize::try_from(index).is_ok_and(|i| i < passages.len());
    let cited = |list: Vec<Citation>| -> Vec<Citation> {
        list.into_iter()
            .filter(|c| in_range(c.passage) && !kotlin::is_blank(&c.label))
            .collect()
    };
    match draft {
        Draft::Explanation { meaning, evidence } if quoted(&evidence) && !kotlin::is_blank(&meaning) => {
            Ok(Draft::Explanation { meaning, evidence })
        }
        Draft::Question { question, quote } if quoted(&quote) && !kotlin::is_blank(&question) => {
            Ok(Draft::Question { question, quote })
        }
        Draft::Summary { summary, quote } if quoted(&quote) && !kotlin::is_blank(&summary) => {
            Ok(Draft::Summary { summary, quote })
        }
        Draft::Explanation { .. } | Draft::Question { .. } | Draft::Summary { .. } => Err(ungrounded()),
        Draft::Answer { title, .. } | Draft::Entity { name: title, .. } if kotlin::is_blank(&title) => {
            Err(ungrounded())
        }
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
        Draft::Definition { .. } => Ok(draft),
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
    let named = |m: &str| m.parse::<usize>().is_ok_and(|n| (1..=count).contains(&n));
    let markers: Vec<&str> = MARKER
        .captures_iter(text)
        .filter_map(|c| c.get(1).map(|m| m.as_str()))
        .collect();
    if !markers.is_empty() && !markers.iter().any(|m| named(m)) {
        return Err(ungrounded());
    }
    let kept = SPACED_MARKER.replace_all(
        text,
        |c: &regex::Captures<'_>| {
            if named(&c[2]) { c[0].to_owned() } else { String::new() }
        },
    );
    let kept = kotlin::trim(&kept);
    if kotlin::is_blank(kept) {
        return Err(ungrounded());
    }
    Ok(Draft::Prose {
        text: kept.to_owned(),
        reasoning: kotlin::trim(reasoning).to_owned(),
    })
}

fn study_item(passages: &[String], item: StudyItem) -> StudyItem {
    let Some(passage) = usize::try_from(item.passage).ok().and_then(|i| passages.get(i)) else {
        return item;
    };
    let quote = kotlin::trim(&item.quote);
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
