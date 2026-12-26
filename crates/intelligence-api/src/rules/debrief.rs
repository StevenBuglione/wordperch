use std::collections::HashMap;

use serde::Serialize;

use super::ask::sentences;
use super::book_names::{BookNames, Hit};
use super::numbers::in_paragraphs;
use super::scope::{Passage, Scope};
use super::study::clipped;
use super::text::{int, string, u};
use super::xray::tally;
use wordperch_core::utf16;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DebriefMoment {
    pub kind: &'static str,
    pub title: String,
    pub quote: String,
    pub href: String,
    pub start: i32,
    pub end: i32,
    pub names: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChapterDebrief {
    pub chapter: i32,
    pub moments: Vec<DebriefMoment>,
    pub met: Vec<String>,
    pub notes: i32,
}

const MARKS: [u16; 3] = [0x22, 0x201C, 0x201D];

fn bare(text: &[u16], (mut from, mut to): (usize, usize)) -> (usize, usize) {
    let mark = |at: usize| text.get(at).is_some_and(|unit| MARKS.contains(unit));
    if to < from + 2 || (from + 1..to - 1).any(mark) {
        return (from, to);
    }
    from += usize::from(mark(from));
    to -= usize::from(mark(to - 1));
    (from, to)
}

pub(crate) fn quoted(p: &Passage, at: usize, limit: usize) -> (Vec<u16>, i32, i32) {
    let own = sentences(&p.text).into_iter().find(|&(_, to)| at < to);
    let (from, to) = bare(&p.text, own.unwrap_or((0, p.text.len())));
    let whole = p.text.get(from..to).unwrap_or_default();
    let (line, kept) = if whole.len() <= limit {
        (whole.to_vec(), whole.len())
    } else {
        let short = u(&clipped(&string(whole), limit));
        let kept = short.len().saturating_sub(1);
        (short, kept)
    };
    let start = p.start + int(from);
    (line, start, (start + int(kept)).min(p.end))
}

fn moment(scope: &Scope, kind: &'static str, title: String, h: &Hit, names: Vec<String>) -> Option<DebriefMoment> {
    let p = scope.passages.get(h.passage)?;
    let (line, start, end) = quoted(p, h.at, 200);
    Some(DebriefMoment {
        kind,
        title,
        quote: string(&line),
        href: p.href.clone(),
        start,
        end,
        names,
    })
}

fn empty(chapter: i32) -> ChapterDebrief {
    ChapterDebrief {
        chapter,
        moments: Vec::new(),
        met: Vec::new(),
        notes: 0,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub href: String,
    pub start: i32,
    pub end: i32,
}

pub fn chapter_debrief(scope: &Scope, chapter: i32) -> ChapterDebrief {
    if scope.up_to.is_none_or(|up_to| !(1..=up_to).contains(&chapter)) {
        return empty(chapter);
    }
    debrief(scope, chapter, &|p| p.chapter == chapter)
}

pub fn printed_debrief(scope: &Scope, chapter: i32, parts: &[Part]) -> ChapterDebrief {
    let holds = |p: &Passage, part: &Part| part.href == p.href && (part.start..part.end).contains(&p.start);
    debrief(scope, chapter, &|p| parts.iter().any(|part| holds(p, part)))
}

fn debrief(scope: &Scope, chapter: i32, inside: &dyn Fn(&Passage) -> bool) -> ChapterDebrief {
    let scope = &in_paragraphs(scope);
    let book = BookNames::new(scope);
    let counts: HashMap<&str, i32> = tally(book.hits.iter().map(|h| h.name.as_str())).into_iter().collect();
    let count = |name: &str| counts.get(name).copied().unwrap_or(0);
    let hits: Vec<&Hit> = book.people().collect();
    let here = |h: &Hit| scope.passages.get(h.passage).is_some_and(inside);
    let mut firsts: Vec<&Hit> = Vec::new();
    let mut first_of: HashMap<&str, usize> = HashMap::new();
    for &h in &hits {
        let Some(&i) = first_of.get(h.name.as_str()) else {
            first_of.insert(&h.name, firsts.len());
            firsts.push(h);
            continue;
        };
        if let Some(first) = firsts.get_mut(i)
            && (h.passage, h.at) < (first.passage, first.at)
        {
            *first = h;
        }
    }
    let mut met: Vec<&Hit> = firsts.into_iter().filter(|h| here(h)).collect();
    met.sort_by_key(|h| std::cmp::Reverse(count(&h.name)));
    let mut moments: Vec<DebriefMoment> = met
        .iter()
        .take(2)
        .filter_map(|h| {
            moment(
                scope,
                "first",
                format!("First time we meet {}", h.name),
                h,
                vec![h.name.clone()],
            )
        })
        .collect();
    if let Some(together) = together(scope, &hits, &here) {
        moments.push(together);
    }
    let within = |note: &super::scope::Note| {
        let holds = |p: &&Passage| p.href == note.href && p.start < note.end && note.start < p.end;
        scope.passages.iter().find(holds).is_some_and(inside)
    };
    let mut mine: Vec<&super::scope::Note> = scope.notes.iter().filter(|note| within(note)).collect();
    let noted = int(mine.len());
    mine.sort_by_key(|n| std::cmp::Reverse(utf16::utf16_len(&n.body)));
    for n in mine.into_iter().take(2) {
        let title = if utf16::is_blank(&n.body) {
            "You highlighted this".to_owned()
        } else {
            format!("You wrote: {}", clipped(&n.body, 80))
        };
        moments.push(DebriefMoment {
            kind: "note",
            title,
            quote: clipped(&n.quote, 200),
            href: n.href.clone(),
            start: n.start,
            end: n.end,
            names: Vec::new(),
        });
    }
    moments.truncate(5);
    ChapterDebrief {
        chapter,
        moments,
        met: met.iter().take(8).map(|h| h.name.clone()).collect(),
        notes: noted,
    }
}

fn together(scope: &Scope, hits: &[&Hit], here: &dyn Fn(&Hit) -> bool) -> Option<DebriefMoment> {
    let mut spans: HashMap<usize, Vec<(usize, usize)>> = HashMap::new();
    let mut told: Vec<((usize, usize), &Hit, Vec<&str>)> = Vec::new();
    for &hit in hits.iter().filter(|hit| here(hit)) {
        let passage = scope.passages.get(hit.passage)?;
        let own = spans.entry(hit.passage).or_insert_with(|| sentences(&passage.text));
        let sentence = (hit.passage, own.partition_point(|&(_, end)| end <= hit.at));
        match told.last_mut().filter(|(at, _, _)| *at == sentence) {
            Some((_, _, names)) if names.contains(&hit.name.as_str()) => {}
            Some((_, _, names)) => names.push(&hit.name),
            None => told.push((sentence, hit, vec![&hit.name])),
        }
    }
    let shared = told.into_iter().rev().filter(|(_, _, names)| names.len() >= 2);
    let (_, hit, names) = shared.max_by_key(|(_, _, names)| names.len())?;
    let mut title = names.iter().take(3).copied().collect::<Vec<_>>().join(" and ");
    if names.len() > 3 {
        title.push_str(", together");
    }
    let names = names.iter().map(|n| (*n).to_owned()).collect();
    moment(scope, "together", title, hit, names)
}

#[cfg(test)]
mod tests;
