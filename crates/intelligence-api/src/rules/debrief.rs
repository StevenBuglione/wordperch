use std::collections::HashMap;

use serde::Serialize;

use super::book_names::{BookNames, Hit};
use super::numbers::in_paragraphs;
use super::scope::{Passage, Scope};
use super::study::clipped;
use super::text::int;
use super::xray::tally;
use wordperch_core::utf16;

mod quote;

pub(crate) use quote::begun;
use quote::{Quote, Written, listed};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DebriefMoment {
    pub kind: &'static str,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub written: Option<String>,
    pub quote: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shown: Option<String>,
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

const LONGEST: usize = 200;

struct Told<'a> {
    kind: &'static str,
    title: String,
    names: Vec<&'a str>,
    passage: usize,
}

fn moment(scope: &Scope, told: Told<'_>, quote: Quote) -> Option<DebriefMoment> {
    let passage = scope.passages.get(told.passage)?;
    let (start, end) = quote.places(passage);
    Some(DebriefMoment {
        kind: told.kind,
        title: told.title,
        written: None,
        shown: quote.shown(&scope.passages),
        quote: quote.line,
        href: passage.href.clone(),
        start,
        end,
        names: told.names.into_iter().map(str::to_owned).collect(),
    })
}

fn met_first(scope: &Scope, written: &Written<'_>, hit: &Hit) -> Option<DebriefMoment> {
    let text = &scope.passages.get(hit.passage)?.text;
    let told = Told {
        kind: "first",
        title: format!("First time we meet {}", hit.name),
        names: vec![&hit.name],
        passage: hit.passage,
    };
    moment(scope, told, Quote::around(text, written.span(hit, text), LONGEST))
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
    let written = Written::of(&book);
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
        .filter_map(|h| met_first(scope, &written, h))
        .collect();
    if let Some(together) = together(scope, &written, &hits, &here, &moments) {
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
        let written = if utf16::is_blank(&n.body) {
            String::new()
        } else {
            clipped(&n.body, 80)
        };
        let title = if written.is_empty() {
            "You highlighted this".to_owned()
        } else {
            format!("You wrote: {written}")
        };
        moments.push(DebriefMoment {
            kind: "note",
            title,
            written: Some(written),
            shown: None,
            quote: clipped(&n.quote, LONGEST),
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

fn held<'a>(spans: &[(&'a str, (usize, usize))], quote: &Quote) -> Vec<&'a str> {
    let mut names = Vec::new();
    for (name, _) in spans.iter().filter(|(_, span)| quote.holds(*span)) {
        if !names.contains(name) {
            names.push(*name);
        }
    }
    names
}

fn together(
    scope: &Scope,
    written: &Written<'_>,
    hits: &[&Hit],
    here: &dyn Fn(&Hit) -> bool,
    shown: &[DebriefMoment],
) -> Option<DebriefMoment> {
    let mut found: Vec<(usize, Quote, Vec<&str>)> = Vec::new();
    let own: Vec<&Hit> = hits.iter().copied().filter(|hit| here(hit)).collect();
    for within in own.chunk_by(|one, other| one.passage == other.passage) {
        let Some(passage) = within.first().and_then(|hit| scope.passages.get(hit.passage)) else {
            continue;
        };
        let spans: Vec<_> = within
            .iter()
            .map(|hit| (hit.name.as_str(), written.span(hit, &passage.text)))
            .collect();
        for (hit, (_, span)) in within.iter().zip(&spans) {
            if found
                .last()
                .is_some_and(|(at, quote, _)| *at == hit.passage && quote.holds(*span))
            {
                continue;
            }
            let quote = Quote::around(&passage.text, *span, LONGEST);
            let names = held(&spans, &quote);
            found.push((hit.passage, quote, names));
        }
    }
    let new = |at: usize, quote: &Quote| {
        let place = scope
            .passages
            .get(at)
            .map(|passage| (passage.href.as_str(), quote.places(passage).0));
        !shown.iter().any(|one| Some((one.href.as_str(), one.start)) == place)
    };
    let shared = found.into_iter().rev();
    let shared = shared.filter(|(at, quote, names)| names.len() >= 2 && new(*at, quote));
    let (passage, quote, names) =
        shared.max_by_key(|(_, quote, names)| (names.len().min(3), quote.whole, names.len()))?;
    let told = Told {
        kind: "together",
        title: listed(names.get(..3).unwrap_or(&names)),
        names,
        passage,
    };
    moment(scope, told, quote)
}

#[cfg(test)]
mod tests;
