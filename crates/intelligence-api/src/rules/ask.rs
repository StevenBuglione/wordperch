mod claims;
pub mod compose;
mod model;
mod parts;
mod plan;
pub(crate) mod quiz;
pub(crate) mod search;
mod terms;

pub use model::for_model;
pub use parts::{AskBar, AskEntry, AskPart, AskTab, NameStat, built_parts, name_stats};
pub use plan::{Intent, Plan, PlannedQuiz, QuizItem, plan_passages, plan_quiz, plan_reading};
pub use quiz::{Challenge, SourceRequest, StudySource, challenges, study_sources};
pub use search::ask_passages;
pub use terms::{Position, ask_position, ask_subjects, ask_terms};

use serde::{Deserialize, Serialize};
use wordperch_core::numeric::Approx;

use super::pattern::{Regex, same_ignoring_case};
use super::scope::{Note, Passage, Scope};
use super::text::{index_of, int, lower, remove_suffix, string, u};
pub use claims::sentences;
use search::{clean, excerpt_of, placed, pronoun_for, sentence_with};
pub(crate) use terms::letter_or_number;
use terms::{is_weak, whole_word};

pub(crate) fn clean_line(s: &str, max: usize) -> Option<String> {
    clean(&u(s), max).map(|v| string(&v))
}

const LONGEST_QUOTE: usize = 240;

pub const UNANSWERED: &str = "ai_answer_empty";
pub const STOPPED: &str = "ai_task_stopped";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AskMoment {
    pub chapter: i32,
    pub label: String,
    pub quote: String,
    #[serde(skip)]
    pub before: Option<String>,
    #[serde(skip)]
    pub after: Option<String>,
    pub href: String,
    pub start: i32,
    pub end: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AskNote {
    pub chapter: Option<i32>,
    pub body: String,
    pub quote: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AskAnswer {
    pub question: String,
    pub book_title: String,
    pub up_to: Option<i32>,
    pub title: String,
    pub subtitle: Option<String>,
    pub facts: Vec<String>,
    pub because: Option<String>,
    pub moments_label: String,
    pub moments: Vec<AskMoment>,
    pub note: Option<AskNote>,
    pub chapters: Vec<i32>,
    pub used_note: bool,
    pub follow_ups: Vec<String>,
    pub written: bool,
    pub empty: Option<String>,
    pub parts: Vec<AskPart>,
    pub open_ui: Option<String>,
    pub components: Vec<String>,
    #[serde(skip)]
    pub prose: Option<String>,
    #[serde(skip)]
    pub reasoning: Option<String>,
}

impl AskAnswer {
    pub fn new(question: &str, up_to: Option<i32>, title: impl Into<String>) -> Self {
        Self {
            question: question.to_owned(),
            book_title: String::new(),
            up_to,
            title: title.into(),
            subtitle: None,
            facts: Vec::new(),
            because: None,
            moments_label: "Moments so far".to_owned(),
            moments: Vec::new(),
            note: None,
            chapters: Vec::new(),
            used_note: false,
            follow_ups: Vec::new(),
            written: false,
            empty: None,
            parts: Vec::new(),
            open_ui: None,
            components: Vec::new(),
            prose: None,
            reasoning: None,
        }
    }

    fn nothing(question: &str, up_to: Option<i32>, title: impl Into<String>, why: impl Into<String>) -> Self {
        Self {
            empty: Some(why.into()),
            ..Self::new(question, up_to, title)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Brief {
    pub question: String,
    pub previous: Option<String>,
    pub about: Option<String>,
    pub known: Option<String>,
    pub excerpts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftMoment {
    pub excerpt: i32,
    pub label: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Draft {
    pub title: String,
    pub subtitle: String,
    pub facts: Vec<String>,
    pub because: String,
    pub moments: Vec<DraftMoment>,
    pub follow_ups: Vec<String>,
    pub open_ui: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Prose {
    pub text: String,
    pub reasoning: String,
}

pub const ANSWER_LAYOUTS: [&str; 6] = [
    "root = Stack([Summary(), Sources()])",
    "root = Stack([Trail(), Summary()])",
    "root = Stack([Recall(), Summary(), Sources()])",
    "root = Stack([Summary(), Compare()])",
    "root = Stack([Summary(), Trail(), Practice()])",
    "root = Stack([Summary(), Sources(), Practice()])",
];

pub(crate) fn cites(p: &Passage, path: &str, from: i32, to: i32, quote: &[u16]) -> bool {
    let Ok(len) = i32::try_from(quote.len()) else {
        return false;
    };
    p.href == path
        && from >= p.start
        && to <= p.end
        && to > from
        && to - from == len
        && !wordperch_core::reading::is_blank(quote)
        && !quote.first().is_some_and(|unit| (0xDC00..=0xDFFF).contains(unit))
        && !quote.last().is_some_and(|unit| (0xD800..=0xDBFF).contains(unit))
        && usize::try_from(from - p.start).is_ok_and(|at| p.text.get(at..at + quote.len()) == Some(quote))
}

pub type Blocks = fn(Option<&str>) -> Vec<String>;

#[derive(Debug, Clone)]
pub enum Asked {
    Done(Box<AskAnswer>),
    Pending(Box<Pending>),
}

#[derive(Debug, Clone)]
pub struct Pending {
    pub brief: Brief,
    pub base: AskAnswer,
    question: String,
    subjects: Vec<String>,
    passages: Vec<Passage>,
    excerpts: Vec<Vec<u16>>,
    focus: Vec<Vec<u16>>,
    explained: Option<Vec<AskMoment>>,
    trusting: bool,
    pointing: bool,
    numbered: bool,
}

fn focus_of(subjects: &[String], terms: &[String]) -> Vec<Vec<u16>> {
    let mut focus: Vec<Vec<u16>> = Vec::new();
    for s in subjects {
        focus.push(u(s));
        focus.extend(s.split(' ').map(u).filter(|w| w.len() >= 3));
    }
    if focus.is_empty() {
        focus = terms.iter().map(|t| u(t)).collect();
    }
    focus
}

fn asked_of(q: &str, position: Option<&Position>, numbered: bool) -> String {
    match position.map(|p| p.label(numbered)) {
        Some(label) if !label.is_empty() => format!("{q} ({label}: the passages below are all from there.)"),
        _ => q.to_owned(),
    }
}

fn no_such_number(q: &str, number: i32) -> AskAnswer {
    AskAnswer::nothing(
        q,
        None,
        format!("Chapter {number}"),
        format!(
            "Ask doesn't know where Chapter {number} is in this book. Say its title, or something that happens in it."
        ),
    )
}

pub fn ask(scope: &Scope, question: &str, previous: Option<&str>) -> Asked {
    let q = wordperch_core::utf16::trim(question).to_owned();
    if scope.up_to.is_none() {
        return Asked::Done(Box::new(AskAnswer::nothing(
            &q,
            None,
            "Start reading first",
            "Ask answers from the pages you've read. Open the book, and ask again once you've started.",
        )));
    }
    if let Some(number) = terms::chapter_asked(&q).filter(|_| !scope.numbered) {
        return Asked::Done(Box::new(no_such_number(&q, number)));
    }
    let so_far = scope
        .reached()
        .map_or_else(String::new, |up_to| format!(", up to Chapter {up_to}"));
    let plan = plan_reading(scope, &q);
    let position = plan.as_ref().and_then(|p| p.position.clone());
    if let Some(ahead) = position.as_ref().and_then(|p| p.ahead) {
        return Asked::Done(Box::new(AskAnswer::nothing(
            &q,
            scope.reached(),
            format!("Chapter {ahead}"),
            match scope.reached() {
                Some(up_to) => {
                    format!(
                        "You're up to Chapter {up_to}. Chapter {ahead} is still ahead, so Ask won't look there yet."
                    )
                }
                None => format!("Chapter {ahead} is still ahead, so Ask won't look there yet."),
            },
        )));
    }
    let source = match previous {
        Some(previous) if ask_subjects(&q).is_empty() && position.is_none() => format!("{previous} {q}"),
        _ => q.clone(),
    };
    let subjects = ask_subjects(&source);
    let within: Option<Vec<i32>> = plan.as_ref().map(|p| p.chapters.clone()).filter(|c| !c.is_empty());
    if let Some(plan) = plan.as_ref().filter(|p| p.intent == Intent::Quiz) {
        return Asked::Done(Box::new(quiz_answer(scope, &q, plan)));
    }
    let found = match &plan {
        Some(plan) if source == q => plan_passages(scope, plan, &q, 8),
        _ => ask_passages(scope, &source, 8, within.as_deref()),
    };
    let passages: Vec<Passage> = found
        .into_iter()
        .filter_map(|i| scope.passages.get(i).cloned())
        .collect();
    let terms: Vec<String> = ask_terms(&source).into_iter().filter(|t| !is_weak(t)).collect();
    let focus = focus_of(&subjects, &terms);
    let note = note_for(scope, within.as_deref(), &focus, &terms);
    if passages.is_empty() {
        let name = subjects.first();
        let there = position.as_ref().map(|p| p.label(scope.numbered));
        let why = match (name, there.filter(|there| !there.is_empty())) {
            (Some(n), Some(there)) => format!("{n} doesn't come up in {there}."),
            (Some(n), None) => format!("{n} doesn't come up in what you've read{so_far}."),
            (None, Some(there)) => format!("Nothing in {there} answers that."),
            (None, None) => format!("Nothing in what you've read answers that yet{so_far}."),
        };
        return Asked::Done(Box::new(AskAnswer::nothing(
            &q,
            scope.reached(),
            name.map_or("Nothing yet", String::as_str),
            why,
        )));
    }
    let brief_question = asked_of(&q, position.as_ref(), scope.numbered);
    let framing = Framing {
        scope,
        q: &q,
        previous,
        note,
        position: position.as_ref(),
    };
    Asked::Pending(Box::new(pending(framing, brief_question, subjects, passages, focus)))
}

fn note_for<'a>(scope: &'a Scope, within: Option<&[i32]>, focus: &[Vec<u16>], terms: &[String]) -> Option<&'a Note> {
    let hrefs: Option<Vec<&str>> = within.map(|w| {
        scope
            .passages
            .iter()
            .filter(|p| w.contains(&p.chapter))
            .map(|p| p.href.as_str())
            .collect()
    });
    let mut notes: Vec<&Note> = scope.notes.iter().collect();
    notes.sort_by_key(|n| wordperch_core::utf16::is_blank(&n.body));
    let words: Vec<Regex> = terms.iter().map(|t| whole_word(t, true)).collect();
    notes.into_iter().find(|n| {
        let low = lower(&u(&format!("{} {}", n.body, n.quote)));
        hrefs.as_ref().is_none_or(|h| h.contains(&n.href.as_str()))
            && (focus.iter().any(|f| index_of(&low, &lower(f)).is_some())
                || words.iter().filter(|r| r.contains(&low)).count() >= 2)
    })
}

#[derive(Clone, Copy)]
struct Framing<'a> {
    scope: &'a Scope,
    q: &'a str,
    previous: Option<&'a str>,
    note: Option<&'a Note>,
    position: Option<&'a Position>,
}

fn pending(
    framing: Framing<'_>,
    brief_question: String,
    subjects: Vec<String>,
    passages: Vec<Passage>,
    focus: Vec<Vec<u16>>,
) -> Pending {
    let Framing {
        scope,
        q,
        previous,
        note,
        position,
    } = framing;
    let excerpts: Vec<Vec<u16>> = passages.iter().map(|p| excerpt_of(&p.text, &focus).0).collect();
    let mut fallback: Vec<AskMoment> = Vec::new();
    for p in &passages {
        if fallback.iter().any(|m| m.chapter == p.chapter.max(0)) {
            continue;
        }
        let line = sentence_with(&p.text, &focus);
        fallback.push(moment(p, &line, &line));
    }
    let mut chapters: Vec<i32> = Vec::new();
    for p in &passages {
        if scope.prints(p.chapter) && !chapters.contains(&p.chapter) {
            chapters.push(p.chapter);
        }
    }
    let first = subjects.first();
    let title = first
        .cloned()
        .unwrap_or_else(|| match position.map(|p| p.label(scope.numbered)) {
            Some(label) if !label.is_empty() => label,
            _ => string(remove_suffix(&u(q), "?")),
        });
    let moments = if fallback.len() <= 5 {
        fallback
    } else {
        let mut picked: Vec<AskMoment> = Vec::new();
        for i in 0..5 {
            let at = super::text::round(f64::from(i) * Approx::<f64>::approx(fallback.len() - 1) / 4.0);
            let Some(m) = fallback.get(at) else {
                continue;
            };
            if !picked.contains(m) {
                picked.push(m.clone());
            }
        }
        picked
    };
    let base = AskAnswer {
        moments_label: pronoun_for(&passages, first.map(String::as_str)).to_owned(),
        moments,
        note: note.map(|n| AskNote {
            chapter: n.chapter,
            body: if wordperch_core::utf16::is_blank(&n.body) {
                n.quote.clone()
            } else {
                n.body.clone()
            },
            quote: n.quote.clone(),
        }),
        chapters,
        used_note: note.is_some(),
        follow_ups: first.map_or_else(Vec::new, |s| vec![format!("Where does {s} first appear?")]),
        ..AskAnswer::new(q, scope.reached(), title)
    };
    Pending {
        brief: Brief {
            question: brief_question,
            previous: previous.map(str::to_owned),
            about: None,
            known: None,
            excerpts: excerpts.iter().map(|e| string(e)).collect(),
        },
        base,
        question: q.to_owned(),
        subjects,
        passages,
        excerpts,
        focus,
        explained: None,
        trusting: false,
        pointing: false,
        numbered: scope.numbered,
    }
}

fn moment(p: &Passage, label: &[u16], quote: &[u16]) -> AskMoment {
    let (start, end) = placed(p, quote);
    AskMoment {
        chapter: p.chapter.max(0),
        label: string(label),
        quote: string(quote),
        before: None,
        after: None,
        href: p.href.clone(),
        start,
        end,
    }
}

fn moment_at(p: &Passage, (from, to): (usize, usize), numbered: bool) -> AskMoment {
    let said = p.text.get(from..to).unwrap_or_default();
    let cut = claims::fitting(said, LONGEST_QUOTE);
    let start = p.start + int(from);
    let (before, after) = claims::around(&p.text, (from, to));
    let (quote, after) = match said.split_at_checked(cut) {
        Some((shown, rest)) if !rest.is_empty() => (claims::left_open(shown), Some(claims::rest_of(rest))),
        _ => (said.to_vec(), after),
    };
    AskMoment {
        chapter: p.chapter.max(0),
        label: super::scope::label(numbered, p.chapter),
        href: p.href.clone(),
        start,
        end: (start + int(cut)).min(p.end),
        before,
        after,
        quote: string(&quote),
    }
}

fn same(a: &[u16], b: &[u16]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(&x, &y)| same_ignoring_case(x, y))
}

fn quiz_answer(scope: &Scope, q: &str, plan: &Plan) -> AskAnswer {
    let label = plan.label(scope.numbered);
    let Some(quiz) = plan_quiz(scope, plan) else {
        let what = if label.is_empty() {
            "what you've read".to_owned()
        } else {
            label.clone()
        };
        let title = if label.is_empty() { "Quiz".to_owned() } else { label };
        return AskAnswer::nothing(
            q,
            scope.reached(),
            title,
            format!("There isn't enough in {what} yet to make a quiz from."),
        );
    };
    let mut moments: Vec<AskMoment> = Vec::new();
    for s in &quiz.sources {
        if moments.iter().any(|m| m.chapter == s.chapter) {
            continue;
        }
        let line = sentence_with(&u(&s.quote), &[]);
        let bare = remove_suffix(&line, "…").len();
        let line = string(&line);
        moments.push(AskMoment {
            chapter: s.chapter,
            label: line.clone(),
            quote: line,
            before: None,
            after: None,
            href: s.href.clone(),
            start: s.start,
            end: s.end.min(s.start + int(bare)),
        });
    }
    let n = quiz.questions.len();
    let where_ = quiz.about();
    let count = if n == 1 {
        "One question".to_owned()
    } else {
        format!("{n} questions")
    };
    AskAnswer {
        because: Some(format!(
            "{count} from {where_}, made from the book's own words as far as you've read."
        )),
        moments,
        chapters: quiz.chapters,
        ..AskAnswer::new(q, scope.reached(), format!("A quiz on {where_}"))
    }
}

pub fn explain_note(scope: &Scope, note_id: &str, question: &str) -> Asked {
    let unavailable = || {
        Asked::Done(Box::new(AskAnswer::nothing(
            question,
            scope.reached(),
            "Passage unavailable",
            "Open the passage and read through the highlight to use its context here.",
        )))
    };
    let Some(note) = scope.notes.iter().find(|n| n.id == note_id && n.placement.is_none()) else {
        return unavailable();
    };
    let quote = u(&note.quote);
    let reached = scope.up_to.unwrap_or(0);
    let Some(at) = scope
        .passages
        .iter()
        .position(|p| p.chapter <= reached && cites(p, &note.href, note.start, note.end, &quote))
    else {
        return unavailable();
    };
    let Some(source) = scope.passages.get(at) else {
        return unavailable();
    };
    let selected = Passage {
        chapter: source.chapter,
        href: source.href.clone(),
        start: note.start,
        end: note.end,
        text: quote.clone(),
    };
    let focus: Vec<Vec<u16>> = terms::terms_of(&lower(super::text::take(&quote, 400)))
        .into_iter()
        .map(|t| u(&t))
        .filter(|t| t.len() > 4)
        .take(5)
        .collect();
    let here = sentence_with(&quote, &focus);
    let distinct = |p: &Passage| p.text.len() >= 30 && !same(&sentence_with(&p.text, &focus), &here);
    let before = scope.passages.get(..at).unwrap_or_default();
    let earlier = before
        .iter()
        .rev()
        .find(|p| {
            p.chapter != selected.chapter
                && focus.iter().any(|f| super::pattern::contains_ignoring_case(&p.text, f))
                && distinct(p)
        })
        .or_else(|| before.iter().rev().find(|p| distinct(p)));
    let earlier = earlier.cloned();
    let evidence: Vec<Passage> = std::iter::once(selected.clone()).chain(earlier).collect();
    let mut moments: Vec<AskMoment> = evidence
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let line = if i == 0 && quote.len() <= 260 {
                quote.clone()
            } else {
                sentence_with(&p.text, &focus)
            };
            moment(p, &line, &line)
        })
        .collect();
    moments.reverse();
    let framing = Framing {
        scope,
        q: question,
        previous: None,
        note: None,
        position: None,
    };
    let mut pending = pending(framing, question.to_owned(), Vec::new(), evidence, focus);
    pending.explained = Some(moments);
    Asked::Pending(Box::new(pending))
}
