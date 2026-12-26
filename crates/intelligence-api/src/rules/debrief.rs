use std::collections::HashMap;

use serde::Serialize;

use super::names::{Hit, NameIndex};
use super::scope::{Passage, Scope};
use super::text::{index_of, int, string, take, trim, trim_end};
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

const STOPS: [u16; 4] = [0x2E, 0x21, 0x3F, 0x0A];
const ELLIPSIS: u16 = 0x2026;

pub fn sentence_around(text: &[u16], at: usize) -> Vec<u16> {
    let from = at.saturating_sub(1).min(text.len().saturating_sub(1));
    let before = text
        .get(..=from)
        .and_then(|head| head.iter().rposition(|u| STOPS.contains(u)));
    let start = match before {
        Some(i) if i < at => i + 1,
        _ => 0,
    };
    let end = text
        .get(at..)
        .and_then(|rest| rest.iter().position(|u| STOPS.contains(u)))
        .map_or(text.len(), |i| at + i + 1);
    let mut line = trim(text.get(start..end.max(start)).unwrap_or_default());
    let quotes = [u16::from(b'"'), 0x201C, 0x201D];
    while let Some((first, rest)) = line.split_first()
        && quotes.contains(first)
    {
        line = rest;
    }
    while let Some((last, rest)) = line.split_last()
        && quotes.contains(last)
    {
        line = rest;
    }
    line.to_vec()
}

pub(crate) fn quoted(p: &Passage, at: usize, limit: usize) -> (Vec<u16>, i32, i32) {
    let whole = sentence_around(&p.text, at);
    let line = if whole.len() <= limit {
        whole
    } else {
        let mut cut = trim_end(take(&whole, limit - 3)).to_vec();
        cut.push(ELLIPSIS);
        cut
    };
    let bare = line.strip_suffix(&[ELLIPSIS]).unwrap_or(&line);
    let found = index_of(&p.text, take(bare, 40)).unwrap_or(0);
    let start = p.start + int(found);
    let end = (start + int(bare.len())).min(p.end);
    (line, start, end)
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
    let book = NameIndex::new(&scope.passages);
    let counts: HashMap<&str, i32> = tally(book.hits.iter().map(|h| h.name.as_str())).into_iter().collect();
    let count = |name: &str| counts.get(name).copied().unwrap_or(0);
    let hits: Vec<&Hit> = book.hits.iter().filter(|h| count(&h.name) >= 2).collect();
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
            format!("You wrote: {}", utf16::take(&n.body, 80))
        };
        moments.push(DebriefMoment {
            kind: "note",
            title,
            quote: utf16::take(&n.quote, 200).into_owned(),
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
    let mut passages: Vec<(usize, Vec<&str>)> = Vec::new();
    for h in hits.iter().filter(|h| here(h)) {
        match passages.iter_mut().find(|(p, _)| *p == h.passage) {
            Some((_, names)) if names.contains(&h.name.as_str()) => {}
            Some((_, names)) => names.push(&h.name),
            None => passages.push((h.passage, vec![&h.name])),
        }
    }
    let mut best: Option<&(usize, Vec<&str>)> = None;
    for entry in passages.iter().filter(|(_, names)| names.len() >= 2) {
        if best.is_none_or(|b| entry.1.len() > b.1.len()) {
            best = Some(entry);
        }
    }
    let (passage, names) = best?;
    let first = names.first()?;
    let h = hits.iter().find(|h| h.passage == *passage && h.name == *first)?;
    let mut title = names.iter().take(3).copied().collect::<Vec<_>>().join(" and ");
    if names.len() > 3 {
        title.push_str(", together");
    }
    let names = names.iter().map(|n| (*n).to_owned()).collect();
    moment(scope, "together", title, h, names)
}
