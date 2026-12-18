//! Ask (Kotlin `assistant/Ask.kt`): a question about one book, answered only from what the reader has read.
//!
//! [`ask`] finds the passages and either answers at once (nothing read yet, a chapter still ahead, a quiz, nothing
//! found) or hands back a [`Pending`] answer: the [`Brief`] a model is sent and the answer without one. Whatever the
//! model writes is checked line by line against the passages ([`Pending::finish`]), or, for a conversation's answer
//! in prose, renumbered and cited ([`Pending::prose`]). [`explain_note`] does the same for a reader's highlight.

mod parts;
mod plan;
pub(crate) mod quiz;
pub(crate) mod search;
mod terms;

pub use parts::{AskBar, AskEntry, AskPart, AskTab, NameStat, built_parts, name_stats};
pub use plan::{Intent, Plan, PlannedQuiz, QuizItem, plan_passages, plan_quiz, plan_reading};
pub use quiz::{Challenge, SourceRequest, StudySource, challenges, study_sources};
pub use search::ask_passages;
pub use terms::{Position, ask_position, ask_subjects, ask_terms};

use serde::{Deserialize, Serialize};

use super::pattern::{Case, P, Regex, same_ignoring_case};
use super::scope::{Note, Passage, Scope};
use super::text::{index_of, lower, remove_suffix, string, trim, u};
use search::{
    about_the_book, clean, echoes_instructions, ends_in_fragment, excerpt_of, grounded, loosely_grounded, placed,
    pronoun_for, sentence_with, short_label, whole_sentences,
};
pub(crate) use terms::letter_or_number;
use terms::{is_weak, whole_word};

/// `clean`/`tidy`: one line of a model's words, squeezed and cut to `max`, or `None`.
pub(crate) fn clean_line(s: &str, max: usize) -> Option<String> {
    clean(&u(s), max).map(|v| string(&v))
}

/// A conversation's model answered with nothing the passages back up, or with nothing at all.
pub const UNANSWERED: &str = "ai_answer_empty";
/// The reader stopped the answer: never replaced by the passages alone.
pub const STOPPED: &str = "ai_task_stopped";

/// `AskMoment`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AskMoment {
    pub chapter: i32,
    pub label: String,
    pub quote: String,
    pub href: String,
    pub start: i32,
    pub end: i32,
}

/// `AskNote`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AskNote {
    pub chapter: Option<i32>,
    pub body: String,
    pub quote: String,
}

/// `AskAnswer`, its fields in Kotlin's order. `prose` and `reasoning` never go on the wire.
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
    /// `AskAnswer(question, upTo = …, title = …)` with every other field its default.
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

/// `AskBrief`: what the model is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Brief {
    pub question: String,
    pub previous: Option<String>,
    pub excerpts: Vec<String>,
}

/// `AskDraftMoment`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftMoment {
    pub excerpt: i32,
    pub label: String,
}

/// `AskDraft`: what the model gives back.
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

/// `ContractTasks.Prose`: a conversation's answer in the model's own words.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Prose {
    pub text: String,
    pub reasoning: String,
}

/// The answers a model may lay out (`answerLayouts`).
pub const ANSWER_LAYOUTS: [&str; 6] = [
    "root = Stack([Summary(), Sources()])",
    "root = Stack([Trail(), Summary()])",
    "root = Stack([Recall(), Summary(), Sources()])",
    "root = Stack([Summary(), Compare()])",
    "root = Stack([Summary(), Trail(), Practice()])",
    "root = Stack([Summary(), Sources(), Practice()])",
];

/// `AskPassage.cites`: the passage holds `quote` exactly at `from..to` of `path`.
pub(crate) fn cites(p: &Passage, path: &str, from: i32, to: i32, quote: &[u16]) -> bool {
    let Ok(len) = i32::try_from(quote.len()) else {
        return false;
    };
    p.href == path
        && from >= p.start
        && to <= p.end
        && to > from
        && to - from == len
        && !crate::reading::is_blank(quote)
        && !(0xDC00..=0xDFFF).contains(&quote[0])
        && !(0xD800..=0xDBFF).contains(&quote[quote.len() - 1])
        && usize::try_from(from - p.start).is_ok_and(|at| p.text.get(at..at + quote.len()) == Some(quote))
}

/// The blocks of an answer's OpenUI layout, or none when it isn't one WordPerch shows (`wordperch_openui::answer`).
pub type Blocks = fn(Option<&str>) -> Vec<String>;

/// The answer, or a model's answer still to be written.
#[derive(Debug, Clone)]
pub enum Asked {
    Done(Box<AskAnswer>),
    Pending(Box<Pending>),
}

/// What a model's answer is checked against: the passages found, their excerpts and the answer without a model.
#[derive(Debug, Clone)]
pub struct Pending {
    pub brief: Brief,
    pub base: AskAnswer,
    question: String,
    subjects: Vec<String>,
    passages: Vec<Passage>,
    excerpts: Vec<Vec<u16>>,
    focus: Vec<Vec<u16>>,
    /// An explanation's moments, set over whatever the model writes.
    explained: Option<Vec<AskMoment>>,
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

/// The question as the model sees it: told which chapters "the last chapter" means.
fn asked_of(q: &str, position: Option<&Position>) -> String {
    match position.map(Position::label) {
        Some(label) if !label.is_empty() => format!("{q} ({label}: the passages below are all from there.)"),
        _ => q.to_owned(),
    }
}

/// `answerQuestion` up to the model: the answer, or what a model is asked and the answer without it.
pub fn ask(scope: &Scope, question: &str, previous: Option<&str>) -> Asked {
    let q = crate::kotlin::trim(question).to_owned();
    let Some(up_to) = scope.up_to else {
        return Asked::Done(Box::new(AskAnswer::nothing(
            &q,
            None,
            "Start reading first",
            "Ask answers from the pages you've read. Open the book, and ask again once you've started.",
        )));
    };
    let plan = plan_reading(scope, &q);
    let position = plan.as_ref().and_then(|p| p.position.clone());
    if let Some(ahead) = position.as_ref().and_then(|p| p.ahead) {
        return Asked::Done(Box::new(AskAnswer::nothing(
            &q,
            Some(up_to),
            format!("Chapter {ahead}"),
            format!("You're up to Chapter {up_to}. Chapter {ahead} is still ahead, so Ask won't look there yet."),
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
    let passages: Vec<Passage> = found.into_iter().map(|i| scope.passages[i].clone()).collect();
    let terms: Vec<String> = ask_terms(&source).into_iter().filter(|t| !is_weak(t)).collect();
    let focus = focus_of(&subjects, &terms);
    let note = note_for(scope, within.as_deref(), &focus, &terms);
    if passages.is_empty() {
        let name = subjects.first();
        let why = match (name, &position) {
            (Some(n), Some(p)) => format!("{n} doesn't come up in {}.", p.label()),
            (Some(n), None) => format!("{n} doesn't come up in what you've read, up to Chapter {up_to}."),
            (None, Some(p)) => format!("Nothing in {} answers that.", p.label()),
            (None, None) => format!("Nothing in what you've read answers that yet, up to Chapter {up_to}."),
        };
        return Asked::Done(Box::new(AskAnswer::nothing(
            &q,
            Some(up_to),
            name.map_or("Nothing yet", String::as_str),
            why,
        )));
    }
    let brief_question = asked_of(&q, position.as_ref());
    Asked::Pending(Box::new(pending(
        scope,
        &q,
        brief_question,
        previous,
        subjects,
        passages,
        focus,
        note,
        position.as_ref(),
    )))
}

/// The note in the reader's own words that is about the question, from the chapters asked about.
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
    notes.sort_by_key(|n| crate::kotlin::is_blank(&n.body));
    let words: Vec<Regex> = terms.iter().map(|t| whole_word(t, true)).collect();
    notes.into_iter().find(|n| {
        let low = lower(&u(&format!("{} {}", n.body, n.quote)));
        hrefs.as_ref().is_none_or(|h| h.contains(&n.href.as_str()))
            && (focus.iter().any(|f| index_of(&low, &lower(f)).is_some())
                || words.iter().filter(|r| r.contains(&low)).count() >= 2)
    })
}

#[allow(clippy::too_many_arguments, reason = "composeAnswer's own parameters")]
fn pending(
    scope: &Scope,
    q: &str,
    brief_question: String,
    previous: Option<&str>,
    subjects: Vec<String>,
    passages: Vec<Passage>,
    focus: Vec<Vec<u16>>,
    note: Option<&Note>,
    position: Option<&Position>,
) -> Pending {
    let excerpts: Vec<Vec<u16>> = passages.iter().map(|p| excerpt_of(&p.text, &focus).0).collect();
    let mut fallback: Vec<AskMoment> = Vec::new();
    for p in &passages {
        if fallback.iter().any(|m| m.chapter == p.chapter) {
            continue;
        }
        let line = sentence_with(&p.text, &focus);
        fallback.push(moment(p, &line, &line));
    }
    let mut chapters: Vec<i32> = Vec::new();
    for p in &passages {
        if !chapters.contains(&p.chapter) {
            chapters.push(p.chapter);
        }
    }
    let first = subjects.first();
    let title = first.cloned().unwrap_or_else(|| match position.map(Position::label) {
        Some(label) if !label.is_empty() => label,
        _ => string(remove_suffix(&u(q), "?")),
    });
    let moments = if fallback.len() <= 5 {
        fallback
    } else {
        let mut picked: Vec<AskMoment> = Vec::new();
        for i in 0..5 {
            #[allow(clippy::cast_precision_loss, reason = "a small count")]
            let m = &fallback[super::text::round(f64::from(i) * (fallback.len() - 1) as f64 / 4.0)];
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
            body: if crate::kotlin::is_blank(&n.body) {
                n.quote.clone()
            } else {
                n.body.clone()
            },
            quote: n.quote.clone(),
        }),
        chapters,
        used_note: note.is_some(),
        follow_ups: first.map_or_else(Vec::new, |s| vec![format!("Where does {s} first appear?")]),
        ..AskAnswer::new(q, scope.up_to, title)
    };
    Pending {
        brief: Brief {
            question: brief_question,
            previous: previous.map(str::to_owned),
            excerpts: excerpts.iter().map(|e| string(e)).collect(),
        },
        base,
        question: q.to_owned(),
        subjects,
        passages,
        excerpts,
        focus,
        explained: None,
    }
}

/// A moment of `p` quoting `quote`, where it sits in the passage.
fn moment(p: &Passage, label: &[u16], quote: &[u16]) -> AskMoment {
    let (start, end) = placed(p, quote);
    AskMoment {
        chapter: p.chapter,
        label: string(label),
        quote: string(quote),
        href: p.href.clone(),
        start,
        end,
    }
}

/// `equals(other, ignoreCase = true)`.
fn same(a: &[u16], b: &[u16]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(&x, &y)| same_ignoring_case(x, y))
}

impl Pending {
    /// The answer with no model to write it.
    pub fn without_model(self) -> AskAnswer {
        let base = self.base.clone();
        self.explain(base)
    }

    /// The answer once the model has written `draft`: `Err` is the failure's reason. `strict` is a conversation's
    /// answer, where a model that fails or writes nothing the passages back up is an error. `blocks` reads the
    /// draft's OpenUI layout (`wordperch_openui::answer`, which this pure crate may not use).
    pub fn finish(
        self,
        draft: Result<Option<Draft>, String>,
        strict: bool,
        blocks: Blocks,
    ) -> Result<AskAnswer, String> {
        let draft = match draft {
            Err(reason) if reason == STOPPED => return Err(reason),
            Err(reason) if strict => {
                return Err(if reason == "openrouter_failed" {
                    UNANSWERED.to_owned()
                } else {
                    reason
                });
            }
            Err(_) | Ok(None) if !strict => return Ok(self.without_model()),
            Err(_) | Ok(None) => return Err(UNANSWERED.to_owned()),
            Ok(Some(draft)) => draft,
        };
        let written = self.written(&draft, strict, blocks)?;
        Ok(self.explain(written))
    }

    fn written(&self, draft: &Draft, strict: bool, blocks: Blocks) -> Result<AskAnswer, String> {
        let parts: Vec<&[u16]> = self.excerpts.iter().map(Vec::as_slice).collect();
        let source = super::text::join(&parts, "\n");
        let base = &self.base;
        let title = match self.subjects.first() {
            Some(s) => s.clone(),
            None => clean(&u(&draft.title), 60)
                .filter(|t| super::pattern::contains_ignoring_case(&source, t))
                .map_or_else(|| base.title.clone(), |t| string(&t)),
        };
        let mut facts: Vec<Vec<u16>> = Vec::new();
        for f in draft.facts.iter().filter_map(|f| clean(&u(f), 90)) {
            let keep = grounded(&f, &source)
                && !about_the_book(&f)
                && !echoes_instructions(&f)
                && !ends_in_fragment(&f, &source);
            if keep && !facts.contains(&f) {
                facts.push(f);
            }
        }
        facts.truncate(4);
        let because = clean(&whole_sentences(&u(&draft.because)), 320)
            .filter(|b| grounded(b, &source) && !about_the_book(b) && !echoes_instructions(b));
        let (title16, base16) = (u(&title), u(&base.title));
        let subtitle = clean(&u(&draft.subtitle), 70).filter(|s| {
            grounded(s, &source)
                && !echoes_instructions(s)
                && !ends_in_fragment(s, &source)
                && !same(s, &title16)
                && !same(s, &base16)
        });
        let moments = self.draft_moments(draft);
        let follow_ups: Vec<String> = draft
            .follow_ups
            .iter()
            .filter_map(|f| clean(&u(f), 60))
            .filter(|f| f.last() == Some(&u16::from(b'?')))
            .take(3)
            .map(|f| string(&f))
            .collect();
        if facts.is_empty() && because.is_none() {
            return if strict {
                Err(UNANSWERED.to_owned())
            } else {
                Ok(base.clone())
            };
        }
        let components = blocks(draft.open_ui.as_deref());
        Ok(AskAnswer {
            title,
            subtitle: subtitle.map(|s| string(&s)),
            facts: facts.iter().map(|f| string(f)).collect(),
            because: because.map(|b| string(&b)),
            open_ui: draft.open_ui.clone().filter(|_| !components.is_empty()),
            components,
            moments: if moments.is_empty() {
                base.moments.clone()
            } else {
                moments
            },
            follow_ups: if follow_ups.is_empty() {
                base.follow_ups.clone()
            } else {
                follow_ups
            },
            written: true,
            ..base.clone()
        })
    }

    fn draft_moments(&self, draft: &Draft) -> Vec<AskMoment> {
        let mut out: Vec<AskMoment> = Vec::new();
        for m in &draft.moments {
            let Some(i) = usize::try_from(m.excerpt).ok().filter(|&i| i < self.passages.len()) else {
                continue;
            };
            let p = &self.passages[i];
            let Some(label) = clean(&u(&m.label), 200).map(|l| short_label(&l, 48)) else {
                continue;
            };
            if !loosely_grounded(&label, &self.excerpts[i]) {
                continue;
            }
            if out.iter().any(|o| o.chapter == p.chapter) {
                continue;
            }
            out.push(moment(p, &label, &sentence_with(&p.text, &self.focus)));
        }
        out.sort_by_key(|m| m.chapter);
        out.truncate(5);
        out
    }

    fn explain(&self, result: AskAnswer) -> AskAnswer {
        let Some(moments) = &self.explained else { return result };
        // Each layout's blocks, as `wordperch_openui::answer` reads them.
        let evidence = if moments.len() > 1 && result.components.iter().any(|c| c == "Compare") {
            "Compare"
        } else if moments.len() > 1 {
            "Trail"
        } else {
            "Sources"
        };
        let lang = format!("root = Stack([Summary(), {evidence}()])");
        let mut chapters: Vec<i32> = Vec::new();
        for m in moments {
            if !chapters.contains(&m.chapter) {
                chapters.push(m.chapter);
            }
        }
        AskAnswer {
            title: "Your passage".to_owned(),
            open_ui: Some(lang),
            components: vec!["Summary".to_owned(), evidence.to_owned()],
            moments: moments.clone(),
            chapters,
            ..result
        }
    }

    /// `answerInProse` once the model has answered: its `[n]` markers renumbered from 1 in the order they first
    /// appear, each a moment. An answer that says nothing, or only the question back, is [`UNANSWERED`].
    pub fn prose(self, reply: Result<Prose, String>) -> Result<AskAnswer, String> {
        let reply = reply?;
        let (spaced, list) = markers();
        let raw = u(&reply.text);
        let joined = list.replace(&raw, |m| {
            let inside = string(m.group(&raw, 1));
            let mut out = String::new();
            for n in inside.split(',') {
                out.push('[');
                out.push_str(crate::kotlin::trim(n));
                out.push(']');
            }
            u(&out)
        });
        let mut order: Vec<usize> = Vec::new();
        let renumbered = spaced.replace(&joined, |m| {
            let i: usize = string(m.group(&joined, 2)).parse().unwrap_or(0);
            if i < 1 || i > self.passages.len() {
                return Vec::new();
            }
            let n = order.iter().position(|&o| o == i).unwrap_or_else(|| {
                order.push(i);
                order.len() - 1
            }) + 1;
            [m.group(&joined, 1).to_vec(), u(&format!("[{n}]"))].concat()
        });
        let text = trim(&renumbered).to_vec();
        let bare = spaced.replace(&text, |_| Vec::new());
        let bare = trim(remove_suffix(trim(&bare), "?")).to_vec();
        let asked = u(&self.question);
        let asked = trim(remove_suffix(trim(&asked), "?"));
        if bare.is_empty() || same(&bare, asked) {
            return Err(UNANSWERED.to_owned());
        }
        let moments: Vec<AskMoment> = order
            .iter()
            .map(|&i| {
                let p = &self.passages[i - 1];
                moment(
                    p,
                    &u(&format!("Chapter {}", p.chapter)),
                    &sentence_with(&p.text, &self.focus),
                )
            })
            .collect();
        let mut chapters: Vec<i32> = Vec::new();
        for m in &moments {
            if !chapters.contains(&m.chapter) {
                chapters.push(m.chapter);
            }
        }
        let title = self
            .subjects
            .first()
            .cloned()
            .unwrap_or_else(|| string(remove_suffix(&u(&self.question), "?")));
        Ok(AskAnswer {
            moments,
            chapters,
            written: true,
            prose: Some(string(&text)),
            reasoning: Some(reply.reasoning).filter(|r| !crate::kotlin::is_blank(r)),
            ..AskAnswer::new(&self.question, self.base.up_to, title)
        })
    }
}

/// `SPACED` (`(\s*)\[(\d{1,3})]`) and `LIST_MARKER` (`\[(\d{1,3}(?:\s*,\s*\d{1,3})+)]`).
fn markers() -> &'static (Regex, Regex) {
    static MARKERS: std::sync::OnceLock<(Regex, Regex)> = std::sync::OnceLock::new();
    MARKERS.get_or_init(|| {
        use super::pattern::{digit, lit, plus, spaces};
        let number = || P::Rep(Box::new(P::One(digit)), 1, 3);
        let spaced = P::Seq(vec![
            P::Cap(1, Box::new(spaces(0))),
            lit("["),
            P::Cap(2, Box::new(number())),
            lit("]"),
        ]);
        let list = P::Seq(vec![
            lit("["),
            P::Cap(
                1,
                Box::new(P::Seq(vec![
                    number(),
                    plus(P::Seq(vec![spaces(0), lit(","), spaces(0), number()])),
                ])),
            ),
            lit("]"),
        ]);
        (Regex::new(spaced, 2, Case::Exact), Regex::new(list, 1, Case::Exact))
    })
}

/// `quizAnswer`: what a quiz covers, with the passages it was made from.
fn quiz_answer(scope: &Scope, q: &str, plan: &Plan) -> AskAnswer {
    let label = plan.label();
    let Some(quiz) = plan_quiz(scope, plan) else {
        let what = if label.is_empty() {
            "what you've read".to_owned()
        } else {
            label.clone()
        };
        let title = if label.is_empty() { "Quiz".to_owned() } else { label };
        return AskAnswer::nothing(
            q,
            scope.up_to,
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
            href: s.href.clone(),
            start: s.start,
            end: s.end.min(s.start + super::text::int(bare)),
        });
    }
    let n = quiz.questions.len();
    let where_ = terms::chapters_label(&quiz.chapters);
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
        ..AskAnswer::new(q, scope.up_to, format!("A quiz on {where_}"))
    }
}

/// `explainNote` up to the model: the reader's highlight explained from it and one earlier passage.
pub fn explain_note(scope: &Scope, note_id: &str, question: &str) -> Asked {
    let unavailable = || {
        Asked::Done(Box::new(AskAnswer::nothing(
            question,
            scope.up_to,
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
    let source = &scope.passages[at];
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
    let before = &scope.passages[..at];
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
    let mut pending = pending(
        scope,
        question,
        question.to_owned(),
        None,
        Vec::new(),
        evidence,
        focus,
        None,
        None,
    );
    pending.explained = Some(moments);
    Asked::Pending(Box::new(pending))
}
