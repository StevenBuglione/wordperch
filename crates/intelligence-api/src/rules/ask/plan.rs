use serde::Serialize;

use super::super::pattern::{Case, P, Regex, alt, lit, spaces};
use super::super::scope::Scope;
use super::quiz::{SourceRequest, StudySource, challenges, study_sources};
use super::search::{ask_passages, chapter_of, in_reading_order};
use super::terms::{Position, ask_position, ask_subjects, ask_terms, chapters_label, is_weak, whole_word};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    Summary,
    Person,
    Why,
    Quiz,
    Search,
}

impl Intent {
    pub fn name(self) -> &'static str {
        match self {
            Self::Summary => "SUMMARY",
            Self::Person => "PERSON",
            Self::Why => "WHY",
            Self::Quiz => "QUIZ",
            Self::Search => "SEARCH",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub intent: Intent,
    pub position: Option<Position>,
    pub subject: Option<String>,
    pub chapters: Vec<i32>,
    pub ahead: Option<i32>,
}

impl Plan {
    pub fn label(&self, numbered: bool) -> String {
        match &self.position {
            Some(p) if !p.chapters.is_empty() => p.label(numbered),
            _ if !numbered => String::new(),
            _ => chapters_label(&self.chapters),
        }
    }
}

struct Cues {
    quiz: Regex,
    why: Regex,
    person: Regex,
    summary: Regex,
    reason: Regex,
}

fn cues() -> &'static Cues {
    static CUES: std::sync::OnceLock<Cues> = std::sync::OnceLock::new();
    CUES.get_or_init(|| {
        let b = || P::Bound;
        let s = || spaces(1);
        let w = lit;
        let seq = P::Seq;
        let ci = |p: P| Regex::new(p, 0, Case::Unicode);
        let reason_words = P::Alt(vec![
            w("because"),
            w("since"),
            seq(vec![w("so"), s(), w("that")]),
            seq(vec![w("in"), s(), w("order"), s(), w("to")]),
            seq(vec![w("to"), s(), w("save")]),
            seq(vec![w("to"), s(), w("protect")]),
            seq(vec![w("to"), s(), w("keep")]),
            seq(vec![w("to"), s(), w("stop")]),
            w("reason"),
            w("owed"),
            w("debt"),
            w("afraid"),
            w("feared"),
            w("wanted"),
            w("needed"),
            seq(vec![w("had"), s(), w("to")]),
            seq(vec![w("said"), s(), alt(&["he", "she", "they"]), s(), w("had")]),
            w("admitted"),
            w("explained"),
            seq(vec![w("told"), s(), alt(&["him", "her", "them"])]),
        ]);
        Cues {
            quiz: ci(P::Alt(vec![
                seq(vec![b(), alt(&["quiz", "test"]), s(), alt(&["me", "my", "us"]), b()]),
                seq(vec![b(), w("quiz"), s(), alt(&["on", "about", "for"]), b()]),
                seq(vec![P::Begin, spaces(0), w("quiz"), b()]),
            ])),
            why: ci(P::Alt(vec![
                seq(vec![
                    P::Begin,
                    spaces(0),
                    P::Alt(vec![
                        seq(vec![w("why"), b()]),
                        seq(vec![w("how"), s(), w("come"), b()]),
                        seq(vec![w("what"), s(), w("made"), b()]),
                        seq(vec![w("for"), s(), w("what"), s(), w("reason"), b()]),
                    ]),
                ]),
                seq(vec![
                    b(),
                    w("what"),
                    s(),
                    w("was"),
                    s(),
                    w("the"),
                    s(),
                    w("reason"),
                    b(),
                ]),
            ])),
            person: ci(seq(vec![
                P::Begin,
                spaces(0),
                alt(&["who", "what"]),
                spaces(0),
                alt(&["is", "was", "are", "were", "'s", "’s"]),
                b(),
            ])),
            summary: ci(seq(vec![
                b(),
                P::Alt(vec![
                    seq(vec![w("summar"), alt(&["y", "ise", "ize"])]),
                    w("recap"),
                    seq(vec![w("catch"), s(), w("me"), s(), w("up")]),
                    seq(vec![w("sum"), s(), w("up")]),
                ]),
                b(),
            ])),
            reason: ci(seq(vec![b(), reason_words, b()])),
        }
    })
}

const REQUEST_WORDS: &[&str] = &["happens", "happening", "quiz", "test", "past", "sum", "story", "plot"];

pub fn plan_reading(scope: &Scope, question: &str) -> Option<Plan> {
    let up_to = scope.up_to?;
    let q = wordperch_core::utf16::trim(question);
    let position = ask_position(q, up_to);
    let subject = ask_subjects(q).into_iter().next();
    let ahead = position.as_ref().and_then(|p| p.ahead);
    let named = position.as_ref().map_or_else(Vec::new, |p| p.chapters.clone());
    let specific = ask_terms(q)
        .iter()
        .any(|t| !is_weak(t) && !REQUEST_WORDS.contains(&t.as_str()));
    let units = super::super::text::u(q);
    let c = cues();
    let intent = if c.quiz.contains(&units) {
        Intent::Quiz
    } else if c.why.contains(&units) {
        Intent::Why
    } else if c.person.contains(&units) && subject.is_some() && position.is_none() {
        Intent::Person
    } else if position.is_some() && subject.is_none() && (!specific || c.summary.contains(&units))
        || c.summary.contains(&units) && subject.is_none()
    {
        Intent::Summary
    } else {
        Intent::Search
    };
    let chapters = if ahead.is_some() {
        Vec::new()
    } else if !named.is_empty() {
        named
    } else if intent == Intent::Quiz {
        vec![up_to]
    } else {
        Vec::new()
    };
    Some(Plan {
        intent,
        position,
        subject,
        chapters,
        ahead,
    })
}

pub fn plan_passages(scope: &Scope, plan: &Plan, question: &str, limit: usize) -> Vec<usize> {
    if plan.ahead.is_some() {
        return Vec::new();
    }
    let within: Option<Vec<i32>> = (!plan.chapters.is_empty()).then(|| plan.chapters.clone());
    match plan.intent {
        Intent::Summary => {
            let all: Option<Vec<i32>> = within.clone().or_else(|| scope.up_to.map(|_| scope.begun()));
            let asked = if plan.subject.is_none() { "" } else { question };
            ask_passages(scope, asked, limit, all.as_deref())
        }
        Intent::Quiz => ask_passages(scope, "", limit, within.as_deref()),
        Intent::Why => why_passages(scope, plan, question, limit, within.as_deref()),
        Intent::Person | Intent::Search => ask_passages(scope, question, limit, within.as_deref()),
    }
}

fn why_passages(scope: &Scope, plan: &Plan, question: &str, limit: usize, within: Option<&[i32]>) -> Vec<usize> {
    let words: Vec<&str> = plan.subject.as_deref().map_or_else(Vec::new, |s| {
        s.split(' ')
            .filter(|w| wordperch_core::utf16::utf16_len(w) >= 3)
            .collect()
    });
    let names: Vec<Regex> = words.iter().map(|w| whole_word(w, false)).collect();
    let same = |a: &str, b: &str| {
        let (a, b) = (super::super::text::u(a), super::super::text::u(b));
        a.len() == b.len()
            && a.iter()
                .zip(&b)
                .all(|(&x, &y)| super::super::pattern::same_ignoring_case(x, y))
    };
    let topic: Vec<Regex> = ask_terms(question)
        .iter()
        .filter(|t| !is_weak(t) && !words.iter().any(|w| same(w, t)))
        .map(|t| whole_word(t, true))
        .collect();
    let pool: Vec<usize> = scope
        .passages
        .iter()
        .enumerate()
        .filter(|(_, p)| within.is_none_or(|w| w.contains(&p.chapter)))
        .map(|(i, _)| i)
        .collect();
    let text = |i: usize| scope.passages.get(i).map_or(&[][..], |p| p.text.as_slice());
    let chapters: Vec<i32> = pool
        .iter()
        .filter(|&&i| names.is_empty() || names.iter().any(|r| r.contains(text(i))))
        .filter_map(|&i| chapter_of(scope, i))
        .collect();
    if chapters.is_empty() {
        return Vec::new();
    }
    let reason = &cues().reason;
    let scored: Vec<(usize, usize)> = pool
        .iter()
        .filter(|&&i| chapter_of(scope, i).is_some_and(|c| chapters.contains(&c)))
        .filter_map(|&i| {
            let about = topic.iter().filter(|r| r.contains(text(i))).count();
            let because = reason.contains(text(i));
            let naming = names.iter().any(|r| r.contains(text(i)));
            let telling = about > 0 || because && (naming || topic.is_empty());
            (telling || naming).then_some((i, about * 2 + if because { 2 } else { 0 } + usize::from(naming)))
        })
        .collect();
    let strong: Vec<(usize, usize)> = scored.iter().copied().filter(|&(_, s)| s >= 2).collect();
    let mut telling = if strong.is_empty() { scored } else { strong };
    telling.sort_by(|a, b| b.1.cmp(&a.1).then(chapter_of(scope, a.0).cmp(&chapter_of(scope, b.0))));
    let mut out: Vec<usize> = telling.into_iter().take(limit).map(|(i, _)| i).collect();
    out.sort_by(|&a, &b| in_reading_order(scope, a, b));
    out
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct QuizItem {
    pub question: String,
    pub choices: Vec<String>,
    pub answer: i32,
    pub explain: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedQuiz {
    pub chapters: Vec<i32>,
    pub questions: Vec<QuizItem>,
    pub sources: Vec<StudySource>,
}

impl PlannedQuiz {
    pub(super) fn about(&self) -> String {
        if self.chapters.is_empty() {
            "what you've read".to_owned()
        } else {
            chapters_label(&self.chapters)
        }
    }
}

fn numbered_only(scope: &Scope, sources: &[StudySource]) -> Vec<StudySource> {
    let shown = |source: &StudySource| StudySource {
        chapter: if scope.prints(source.chapter) {
            source.chapter
        } else {
            0
        },
        ..source.clone()
    };
    sources.iter().map(shown).collect()
}

pub fn plan_quiz(scope: &Scope, plan: &Plan) -> Option<PlannedQuiz> {
    const COUNT: usize = 5;
    if plan.intent != Intent::Quiz || plan.ahead.is_some() || plan.chapters.is_empty() {
        return None;
    }
    let sources: Vec<StudySource> = plan
        .chapters
        .iter()
        .flat_map(|&c| {
            let request = SourceRequest {
                mode: "quiz".into(),
                chapter: Some(c),
                depth: "standard".into(),
                ..SourceRequest::default()
            };
            study_sources(scope, &request)
        })
        .take(12)
        .collect();
    if sources.is_empty() {
        return None;
    }
    let made: Vec<_> = challenges(&numbered_only(scope, &sources), COUNT, &[], 0, 0, 0)
        .into_iter()
        .filter(|c| c.options.len() >= 2 && c.correct.len() == 1)
        .take(COUNT)
        .collect();
    if made.is_empty() {
        return None;
    }
    let questions = made
        .iter()
        .filter_map(|c| {
            let source = sources.get(c.source)?;
            Some(QuizItem {
                question: c.prompt.clone(),
                choices: c.options.clone(),
                answer: c.correct.first().copied().unwrap_or_default(),
                explain: match scope.says(source.chapter) {
                    Some(chapter) => format!("From {chapter}: {}", c.why),
                    None => c.why.clone(),
                },
            })
        })
        .collect();
    let used: Vec<StudySource> = made.iter().filter_map(|c| sources.get(c.source).cloned()).collect();
    let mut chapters: Vec<i32> = Vec::new();
    for s in &used {
        if scope.prints(s.chapter) && !chapters.contains(&s.chapter) {
            chapters.push(s.chapter);
        }
    }
    chapters.sort_unstable();
    Some(PlannedQuiz {
        chapters,
        questions,
        sources: used,
    })
}
