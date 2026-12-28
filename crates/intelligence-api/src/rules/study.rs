mod guide;
mod history;
mod patterns;
mod quality;

pub use super::ask::{Challenge, StudySource};
pub use guide::{Progress, build_study_page, source_only_question, supported_study_text};
pub use history::{Answered, StudyHistory};
pub use quality::passed;

use serde::Deserialize;

use super::pattern::contains_ignoring_case;
use super::scope::Scope;
use super::text::u;
use wordperch_core::reading::sentences::ends_shortened;
use wordperch_core::utf16;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase", default)]
pub struct StudyRequest {
    pub mode: String,
    pub chapter: Option<i32>,
    pub depth: String,
    pub count: i32,
    pub note_id: Option<String>,
    pub lens: String,
    pub session: Option<String>,
    pub index: i32,
    pub picks: Vec<i32>,
    pub restart: bool,
    pub choice: Option<String>,
    pub operation_id: Option<String>,
    pub compare_to: Option<String>,
    pub resume_only: bool,
    pub from: Option<i32>,
    pub person: Option<String>,
}

impl Default for StudyRequest {
    fn default() -> Self {
        Self {
            mode: "recap".into(),
            chapter: None,
            depth: "standard".into(),
            count: 5,
            note_id: None,
            lens: "meaning".into(),
            session: None,
            index: 0,
            picks: Vec::new(),
            restart: false,
            choice: None,
            operation_id: None,
            compare_to: None,
            resume_only: false,
            from: None,
            person: None,
        }
    }
}

impl StudyRequest {
    pub fn excerpt_count(&self, page: &StudyPage) -> usize {
        if self.mode == "explain" && self.lens != "context" {
            1
        } else {
            page.sources.len()
        }
    }

    pub fn sources(&self) -> super::ask::SourceRequest {
        super::ask::SourceRequest {
            mode: self.mode.clone(),
            chapter: self.chapter,
            depth: self.depth.clone(),
            note_id: self.note_id.clone(),
            from: self.from,
            person: self.person.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudyBlock {
    pub kind: String,
    pub sources: Vec<usize>,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub ai: bool,
}

impl StudyBlock {
    pub fn new(kind: &str, sources: Vec<usize>, text: &str, ai: bool) -> Self {
        Self {
            kind: kind.to_owned(),
            sources,
            text: text.to_owned(),
            ai,
        }
    }

    pub fn can_save(&self, mode: &str) -> bool {
        (mode == "explain" || mode == "recap")
            && self.ai
            && self.sources.len() == 1
            && EXPLANATORY.contains(&self.kind.as_str())
            && !utf16::is_blank(&self.text)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StudyRecord {
    pub complete: i32,
    pub correct: i32,
    pub attempts: i32,
    pub weak: Vec<String>,
    pub recent: Vec<String>,
    pub pending: i32,
    pub total: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudyPage {
    pub mode: String,
    #[serde(default)]
    pub up_to: Option<i32>,
    #[serde(default)]
    pub chapter: Option<i32>,
    #[serde(default)]
    pub sources: Vec<StudySource>,
    #[serde(default)]
    pub blocks: Vec<StudyBlock>,
    #[serde(default)]
    pub questions: Vec<Challenge>,
    #[serde(default)]
    pub session: Option<String>,
    #[serde(default)]
    pub results: Vec<bool>,
    #[serde(default)]
    pub record: StudyRecord,
    #[serde(default)]
    pub preparing: bool,
    #[serde(default)]
    pub cached: bool,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub requested: Option<i32>,
    #[serde(default)]
    pub from: Option<i32>,
    #[serde(default)]
    pub person: Option<String>,
    #[serde(default)]
    pub withheld: i32,
    #[serde(default)]
    pub numbered: Option<bool>,
}

pub const COMPONENTS: [&str; 16] = [
    "Meaning",
    "Detail",
    "Context",
    "Definition",
    "Contrast",
    "Timeline",
    "Connections",
    "TurningPoint",
    "Evidence",
    "Highlights",
    "Question",
    "Recap",
    "Characters",
    "Reasoning",
    "Analogy",
    "Motivation",
];

pub const QUIZ_TYPES: [&str; 9] = [
    "Choice",
    "Recall",
    "Sequence",
    "Match",
    "TrueFalse",
    "Cloze",
    "Attribution",
    "Cause",
    "Motivation",
];

pub const EXPLANATORY: [&str; 8] = [
    "Meaning",
    "Context",
    "Definition",
    "Motivation",
    "TurningPoint",
    "Reasoning",
    "Analogy",
    "Recap",
];

impl StudyPage {
    pub fn of(mode: &str) -> Self {
        Self {
            mode: mode.to_owned(),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn saying(self, code: &str, message: impl Into<String>) -> Self {
        Self {
            message: Some(message.into()),
            code: Some(code.to_owned()),
            ..self
        }
    }

    pub fn valid(&self) -> bool {
        if self.requested.is_some_and(|r| !(1..=10).contains(&r)) {
            return false;
        }
        if self.withheld < 0
            || self
                .from
                .is_some_and(|from| from < 1 || self.sources.iter().any(|s| s.chapter > 0 && s.chapter < from))
        {
            return false;
        }
        if let Some(person) = &self.person {
            let person = u(person);
            if self.sources.iter().any(|s| !contains(&u(&s.quote), &person)) {
                return false;
            }
        }
        if self.sources.len() > 32
            || self.blocks.len() > 36
            || self.questions.len() > 10
            || self.results.len() > self.questions.len()
        {
            return false;
        }
        let up_to = self.up_to.unwrap_or(0);
        if self.sources.iter().any(|s| {
            !(0..=up_to).contains(&s.chapter)
                || s.start < 0
                || s.end <= s.start
                || utf16::is_blank(&s.quote)
                || self.chapter.is_some_and(|c| s.chapter != c)
        }) {
            return false;
        }
        let count = self.sources.len();
        if self.blocks.iter().any(|b| {
            !COMPONENTS.contains(&b.kind.as_str()) || b.sources.is_empty() || b.sources.iter().any(|&n| n >= count)
        }) {
            return false;
        }
        if self.blocks.iter().any(|b| {
            b.kind == "Detail"
                && (utf16::is_blank(&b.text)
                    || b.sources
                        .first()
                        .and_then(|&n| self.sources.get(n))
                        .is_none_or(|source| !contains_ignoring_case(&u(&source.quote), &u(&b.text))))
        }) {
            return false;
        }
        self.questions.iter().all(|q| valid_question(q, count))
    }

    pub fn generated(&self) -> bool {
        self.blocks.iter().any(|b| b.ai) || self.questions.iter().any(|q| q.ai)
    }

    pub fn authorized(&self, scope: &Scope) -> bool {
        if !self.valid() || scope.up_to.unwrap_or(0) < self.up_to.unwrap_or(0) {
            return false;
        }
        self.sources.iter().all(|s| {
            let quote = u(&s.quote);
            scope
                .passages
                .iter()
                .any(|p| p.chapter.max(0) == s.chapter && super::ask::cites(p, &s.href, s.start, s.end, &quote))
        })
    }
}

fn valid_question(q: &Challenge, sources: usize) -> bool {
    let options = q.options.len();
    let distinct = q
        .correct
        .iter()
        .enumerate()
        .all(|(i, c)| !q.correct.iter().take(i).any(|before| before == c));
    let size = if q.kind == "Sequence" || q.kind == "Match" {
        q.correct.len() == options
    } else {
        q.correct.len() == 1
    };
    QUIZ_TYPES.contains(&q.kind.as_str())
        && q.source < sources
        && !utf16::is_blank(&q.prompt)
        && !q.correct.is_empty()
        && (1..=8).contains(&options)
        && distinct
        && q.correct.iter().all(|&c| usize::try_from(c).is_ok_and(|c| c < options))
        && size
}

fn contains(text: &[u16], other: &[u16]) -> bool {
    super::text::contains(text, other)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudyLine {
    pub source: usize,
    pub component: String,
    pub point: String,
    pub prompt: String,
    pub answer: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StudyDraft {
    pub items: Vec<StudyLine>,
}

pub fn clipped(text: &str, max: usize) -> String {
    let units = u(text);
    if units.len() <= max {
        return text.to_owned();
    }
    let mut cut = super::text::take(&units, max.saturating_sub(1)).to_vec();
    while cut.last().is_some_and(|c| (0xD800..=0xDBFF).contains(c)) {
        cut.pop();
    }
    let between = |line: &[u16]| line.iter().rposition(|&c| c == u16::from(b' '));
    let mut word = match between(&cut) {
        Some(at) if at >= max / 2 => cut.get(..at).unwrap_or_default(),
        _ => &cut,
    };
    while word.strip_suffix(&[0x2E]).is_some_and(ends_shortened)
        && let Some(at) = between(word)
    {
        word = word.get(..at).unwrap_or_default();
    }
    let end = super::text::trim_end_by(word, super::text::any_of(" ,;:—–-"));
    let mut out = super::text::string(end);
    out.push('…');
    out
}
