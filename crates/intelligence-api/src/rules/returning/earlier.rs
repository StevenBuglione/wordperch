use std::collections::{BTreeMap, BTreeSet};

use super::material::{Cut, length};
use crate::rules::ask::sentences;
use crate::rules::scope::{Passage, order};
use crate::rules::text::{is_space, take};

const MOST: usize = 24_000;
const NEAREST: usize = 3;
const HEADING: usize = 80;
const FULL: Share = Share { begins: 300, ends: 600 };
const LEAST: Share = Share { begins: 40, ends: 80 };

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Share {
    begins: usize,
    ends: usize,
}

impl Share {
    const fn whole(self) -> usize {
        self.begins + self.ends
    }

    fn of(each: usize) -> Self {
        Self {
            begins: FULL.begins.min(each / 3),
            ends: FULL.ends.min(each * 2 / 3),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sentences {
    Whole,
    CutShort,
}

pub(super) struct Earlier {
    pub(super) cuts: BTreeSet<Cut>,
    pub(super) left_out: bool,
}

fn nearest_first(chapters: usize) -> Vec<Share> {
    let least = |near: usize| near * FULL.whole() + (chapters - near) * LEAST.whole();
    let Some(near) = (0..=NEAREST.min(chapters)).rev().find(|&near| least(near) <= MOST) else {
        return vec![LEAST; MOST / LEAST.whole()];
    };
    let rest = chapters - near;
    let each = Share::of((MOST - near * FULL.whole()) / rest.max(1));
    [vec![FULL; near], vec![each; rest]].concat()
}

fn begins(passages: &[Passage], own: &[usize], most: usize, sentence: Sentences) -> Option<Cut> {
    let &at = own
        .iter()
        .find(|&&at| passages.get(at).is_some_and(|one| one.text.len() > HEADING))?;
    let text = &passages.get(at)?.text;
    let spans = sentences(text);
    let mut stops = spans.iter().map(|span| span.1).skip_while(|&to| to < HEADING.min(most));
    let fits = stops.clone().take_while(|&to| to <= most).last();
    let to = match (fits, sentence) {
        (Some(fits), _) => fits,
        (None, Sentences::Whole) => stops.next()?.min(FULL.ends),
        (None, Sentences::CutShort) => {
            let space = text.get(..=most)?.iter().rposition(|&unit| is_space(unit));
            space.unwrap_or_else(|| take(text, most).len())
        }
    };
    Some((at, 0, to))
}

fn last_part(text: &[u16], most: usize, sentence: Sentences) -> Option<usize> {
    let spans = sentences(text);
    let begins = spans.iter().rev().map(|span| span.0);
    let fits = begins.take_while(|from| text.len() - from <= most).last();
    match (fits, sentence) {
        (Some(fits), _) => Some(fits),
        (None, Sentences::Whole) => Some(spans.last()?.0.max(text.len().saturating_sub(FULL.ends))),
        (None, Sentences::CutShort) => {
            let from = text.len().saturating_sub(most);
            let after = text.get(from..)?;
            let space = after.iter().position(|&unit| is_space(unit));
            let half = usize::from(after.first().is_some_and(|unit| (0xDC00..=0xDFFF).contains(unit)));
            Some(from + space.map_or(half, |space| space + 1))
        }
    }
}

fn ends(passages: &[Passage], own: &[usize], most: usize, sentence: Sentences) -> Vec<Cut> {
    let mut left = most;
    let mut kept = Vec::new();
    for &at in own.iter().rev() {
        let Some(text) = passages.get(at).map(|passage| &passage.text) else {
            break;
        };
        if text.len() > left {
            let last = last_part(text, most, sentence).filter(|_| kept.is_empty());
            kept.extend(last.map(|from| (at, from, text.len())));
            break;
        }
        kept.push((at, 0, text.len()));
        left -= text.len();
    }
    kept
}

fn told(passages: &[Passage], chapters: &[&Vec<usize>], shares: &[Share], sentence: Sentences) -> BTreeSet<Cut> {
    let mut kept = BTreeSet::new();
    for (own, share) in chapters.iter().zip(shares) {
        let mut last = ends(passages, own, share.ends, sentence);
        if let Some((at, from, to)) = begins(passages, own, share.begins, sentence) {
            match last.iter_mut().find(|cut| cut.0 == at && cut.1 <= to) {
                Some(meets) => meets.1 = from,
                None => last.push((at, from, to)),
            }
        }
        kept.extend(last);
    }
    kept
}

pub(super) fn earlier(before: &[Passage]) -> Earlier {
    let mut chapters: BTreeMap<(i32, bool), Vec<usize>> = BTreeMap::new();
    for (at, passage) in before.iter().enumerate() {
        chapters.entry(order(passage.chapter)).or_default().push(at);
    }
    let newest: Vec<&Vec<usize>> = chapters.values().rev().collect();
    let shares = nearest_first(newest.len());
    let told = |sentence| told(before, &newest, &shares, sentence);
    let whole = told(Sentences::Whole);
    let fits = whole.iter().map(|&cut| length(cut)).sum::<usize>() <= MOST;
    Earlier {
        cuts: if fits { whole } else { told(Sentences::CutShort) },
        left_out: shares.len() < newest.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_chapters_are_shortened_last() {
        for chapters in 0..=26 {
            assert_eq!(nearest_first(chapters), vec![FULL; chapters], "{chapters}");
        }
        for (chapters, near) in [(27, 3), (61, 3), (150, 3), (180, 3), (185, 2), (193, 1), (200, 0)] {
            let shares = nearest_first(chapters);
            assert_eq!(shares.len(), chapters);
            let (nearest, rest) = shares.split_at(near);
            assert!(nearest.iter().all(|&share| share == FULL), "{chapters}: {nearest:?}");
            let first = rest[0];
            assert!(rest.iter().all(|&share| share == first), "{chapters}: {rest:?}");
            assert!(first != FULL && first.begins >= LEAST.begins && first.ends >= LEAST.ends);
            assert!(shares.iter().map(|share| share.whole()).sum::<usize>() <= MOST);
        }
        assert_eq!(nearest_first(201), vec![LEAST; 200], "only the oldest are left out");
    }
}
