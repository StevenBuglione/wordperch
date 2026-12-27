use super::super::scope::{Passage, Scope};
use super::super::text::string;
use super::plan::{plan_passages, plan_reading};
use super::search::{ask_passages, excerpt_within};
use super::terms::{ask_subjects, ask_terms, is_weak};
use super::{Framing, Pending, focus_of, pending};
use wordperch_core::reading::at;

const PASSAGES: usize = 12;
const LONGEST: usize = 1_200;
const NEWEST: usize = 8;

fn joined(first: &Passage, second: &Passage) -> Option<Passage> {
    let gap = at(second.start.checked_sub(first.end)?.max(0));
    let fits = first.text.len() + gap + second.text.len() <= LONGEST;
    (first.href == second.href && second.start >= first.end && fits).then(|| {
        let mut text = first.text.clone();
        text.resize(text.len() + gap, 0x0A);
        text.extend_from_slice(&second.text);
        Passage {
            end: second.end,
            text,
            ..first.clone()
        }
    })
}

fn widened(scope: &Scope, found: usize) -> Option<Passage> {
    let mut passage = scope.passages.get(found)?.clone();
    let (mut before, mut after) = (found, found);
    loop {
        let next = scope.passages.get(after + 1).and_then(|p| joined(&passage, p));
        if let Some(wider) = &next {
            passage.clone_from(wider);
            after += 1;
        }
        let earlier = before.checked_sub(1).and_then(|i| scope.passages.get(i));
        let last = earlier.and_then(|p| joined(p, &passage));
        if let Some(wider) = &last {
            passage.clone_from(wider);
            before -= 1;
        }
        if next.is_none() && last.is_none() {
            return Some(passage);
        }
    }
}

fn spans(scope: &Scope, found: &[usize]) -> Vec<Passage> {
    let mut out: Vec<Passage> = Vec::new();
    for &i in found {
        let Some(own) = scope.passages.get(i) else { continue };
        let covered = out
            .iter()
            .any(|p| p.href == own.href && p.start <= own.start && own.end <= p.end);
        if !covered {
            out.extend(widened(scope, i));
        }
    }
    out
}

pub fn for_model(scope: &Scope, question: &str, previous: Option<&str>) -> Pending {
    let q = wordperch_core::utf16::trim(question).to_owned();
    let plan = plan_reading(scope, &q);
    let position = plan.as_ref().and_then(|p| p.position.clone());
    let source = match previous {
        Some(previous) if ask_subjects(&q).is_empty() && position.is_none() => format!("{previous} {q}"),
        _ => q.clone(),
    };
    let subjects = ask_subjects(&source);
    let mut found = match &plan {
        Some(plan) if source == q => plan_passages(scope, plan, &q, PASSAGES),
        _ => ask_passages(scope, &source, PASSAGES, None),
    };
    if found.is_empty() && plan.as_ref().is_none_or(|p| p.ahead.is_none()) {
        let total = scope.passages.len();
        found = (total.saturating_sub(NEWEST)..total).collect();
    }
    let passages = spans(scope, &found);
    let terms: Vec<String> = ask_terms(&source).into_iter().filter(|t| !is_weak(t)).collect();
    let focus = focus_of(&subjects, &terms);
    let excerpts: Vec<Vec<u16>> = passages
        .iter()
        .map(|p| excerpt_within(&p.text, &focus, LONGEST).0)
        .collect();
    let framing = Framing {
        scope,
        q: &q,
        previous,
        note: None,
        position: position.as_ref(),
    };
    let mut asked = pending(framing, q.clone(), subjects, passages, focus);
    asked.brief.excerpts = excerpts
        .iter()
        .zip(&asked.passages)
        .map(|(text, p)| match scope.says(p.chapter) {
            Some(chapter) => format!("({chapter}) {}", string(text)),
            None => string(text),
        })
        .collect();
    asked.excerpts = excerpts;
    asked.trusting()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::ask::{Asked, ask};
    use crate::rules::text::u;

    fn scope() -> Scope {
        let line = |chapter: i32, start: i32, text: &str| Passage {
            chapter,
            href: format!("c{chapter}"),
            start,
            end: start + i32::try_from(text.len()).unwrap(),
            text: u(text),
        };
        Scope {
            up_to: Some(2),
            numbered: true,
            passages: vec![
                line(1, 0, "Mara rowed to the lighthouse."),
                line(1, 31, "The bell rang twice."),
                line(2, 0, "Nobody answered the door."),
            ],
            notes: Vec::new(),
        }
    }

    #[test]
    fn a_chapters_number_finds_nothing_where_the_book_prints_none() {
        let named = Scope {
            numbered: false,
            ..scope()
        };
        for question in ["Go to chapter 2", "What happens in chapter 2?"] {
            let Asked::Done(answer) = ask(&named, question, None) else {
                panic!("{question} was looked up by counting the files");
            };
            let answer = format!("{answer:?}");
            assert!(answer.contains("This book doesn't number its chapters"), "{answer}");
            assert!(!answer.contains("Nobody answered the door"), "{answer}");
        }
    }

    #[test]
    fn a_passage_grows_to_its_neighbours_and_keeps_its_place() {
        let asked = for_model(&scope(), "Who is Mara?", None);
        assert_eq!(
            asked.brief.excerpts,
            ["(Chapter 1) Mara rowed to the lighthouse.\n\nThe bell rang twice."]
        );
        assert_eq!((asked.passages[0].start, asked.passages[0].end), (0, 51));
    }

    #[test]
    fn a_question_that_matches_nothing_still_carries_the_newest_pages() {
        for question in ["Hello there", "Tell me about Zorblax", "Make me a quiz"] {
            assert!(
                !for_model(&scope(), question, None).brief.excerpts.is_empty(),
                "{question}"
            );
        }
        assert_eq!(
            for_model(&Scope::default(), "Hello", None).brief.excerpts,
            Vec::<String>::new()
        );
    }
}
