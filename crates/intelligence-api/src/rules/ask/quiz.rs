use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::super::book_names::{BookNames, Hit};
use super::super::pattern::{Case, P, Regex, plus, spaces};
use super::super::scope::{Passage, Scope};
use super::super::text::{index_of, int, lower, string, take, trim_end, u};
use super::cites;
use super::terms::{letter_or_number, terms_of};

const NAMES: usize = 5;

mod challenge;

pub use challenge::challenges;
pub(crate) use challenge::{Standing, computed, pick};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudySource {
    pub chapter: i32,
    pub href: String,
    pub start: i32,
    pub end: i32,
    pub quote: String,
    #[serde(default)]
    pub names: Vec<String>,
    #[serde(default)]
    pub highlighted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chapter_title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Challenge {
    pub kind: String,
    pub prompt: String,
    pub options: Vec<String>,
    pub correct: Vec<i32>,
    pub source: usize,
    pub why: String,
    #[serde(default)]
    pub ai: bool,
}

#[derive(Debug, Clone, Default)]
pub struct SourceRequest {
    pub mode: String,
    pub chapter: Option<i32>,
    pub depth: String,
    pub note_id: Option<String>,
    pub from: Option<i32>,
    pub person: Option<String>,
}

fn stop(cp: u32) -> bool {
    matches!(cp, 0x2E | 0x21 | 0x3F | 0x2026)
}

fn windows_pattern() -> &'static Regex {
    static PATTERN: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    PATTERN.get_or_init(|| {
        let newline = |cp: u32| cp == 0x0A;
        Regex::new(
            P::Alt(vec![P::Seq(vec![P::After(stop), spaces(1)]), plus(P::One(newline))]),
            0,
            Case::Exact,
        )
    })
}

fn excerpt_windows(p: &Passage) -> Vec<Passage> {
    let text = &p.text;
    if text.len() <= 155 {
        return vec![p.clone()];
    }
    let mut out = Vec::new();
    let mut start = 0;
    while start < text.len() {
        let stop = text.len().min(start + 325);
        let window = text.get(start..stop).unwrap_or_default();
        let end = start + window_cut(window, stop == text.len());
        let piece = trim_end(text.get(start..end).unwrap_or_default());
        if !piece.is_empty() {
            let from = p.start + int(start);
            out.push(Passage {
                chapter: p.chapter,
                href: p.href.clone(),
                start: from,
                end: p.end.min(from + int(piece.len())),
                text: piece.to_vec(),
            });
        }
        start = end;
        while text
            .get(start)
            .is_some_and(|&unit| wordperch_core::reading::unit_is_whitespace(unit))
        {
            start += 1;
        }
    }
    out
}

fn window_cut(window: &[u16], last: bool) -> usize {
    if window.len() < 155 {
        return window.len();
    }
    let cut = windows_pattern()
        .find_all(window)
        .into_iter()
        .find(|f| f.start >= 56)
        .map(|f| f.start);
    cut.unwrap_or_else(|| {
        if last {
            return window.len();
        }
        match window.iter().rposition(|&c| c == u16::from(b' ')) {
            Some(i) if i > 0 => i,
            _ => window.len() - usize::from(window.last().is_some_and(|c| (0xD800..=0xDBFF).contains(c))),
        }
    })
}

fn marked(notes: &HashMap<&str, Vec<(i32, i32)>>, p: &Passage) -> bool {
    notes
        .get(p.href.as_str())
        .is_some_and(|list| list.iter().any(|&(s, e)| s >= p.start && e <= p.end))
}

fn anchored(scope: &Scope, passages: &[Passage], id: &str) -> Option<Vec<Passage>> {
    let note = scope.notes.iter().find(|n| n.id == id && n.placement.is_none())?;
    let quote = u(&note.quote);
    let location = passages
        .iter()
        .position(|p| cites(p, &note.href, note.start, note.end, &quote))?;
    let terms: Vec<Vec<u16>> = terms_of(&lower(&quote))
        .into_iter()
        .map(|t| u(&t))
        .filter(|t| t.len() >= 4)
        .take(10)
        .collect();
    let prior: Vec<&Passage> = passages
        .get(..location)
        .unwrap_or_default()
        .iter()
        .filter(|p| p.text.len() >= 32)
        .collect();
    let prior = prior.get(prior.len().saturating_sub(3000)..).unwrap_or_default();
    let count = |p: &Passage| {
        let low = lower(&p.text);
        terms.iter().filter(|t| index_of(&low, t).is_some()).count()
    };
    let mut linked: Vec<&Passage> = prior.to_vec();
    linked.sort_by_key(|p| std::cmp::Reverse(count(p)));
    let mut chosen: Vec<&Passage> = linked.into_iter().filter(|p| count(p) > 0).take(3).collect();
    if let Some(last) = prior.last()
        && !chosen.contains(last)
    {
        chosen.push(last);
    }
    let at = |p: &Passage| passages.iter().position(|q| q == p).unwrap_or(usize::MAX);
    chosen.sort_by_key(|p| at(p));
    let mut out: Vec<Passage> = chosen.into_iter().cloned().collect();
    out.push(Passage {
        chapter: passages.get(location)?.chapter,
        href: note.href.clone(),
        start: note.start,
        end: note.end,
        text: quote,
    });
    Some(out)
}

pub(crate) fn named(person: &str) -> Regex {
    Regex::new(
        P::Seq(vec![
            P::NotAfter(letter_or_number),
            P::Lit(u(person)),
            P::NotBefore(letter_or_number),
        ]),
        0,
        Case::Exact,
    )
}

pub fn study_sources(scope: &Scope, request: &SourceRequest) -> Vec<StudySource> {
    let Some(up_to) = scope.up_to else { return Vec::new() };
    let known = |c: i32| (1..=up_to).contains(&c) || scope.passages.iter().any(|p| p.chapter == c);
    if request.chapter.is_some_and(|c| !known(c)) || request.from.is_some_and(|c| !(1..=up_to).contains(&c)) {
        return Vec::new();
    }
    let onward = |p: &Passage| request.from.is_none_or(|from| p.chapter.abs() >= from);
    let passages: Vec<Passage> = scope
        .passages
        .iter()
        .filter(|p| onward(p) && request.chapter.is_none_or(|c| p.chapter == c))
        .cloned()
        .collect();
    let mut notes: HashMap<&str, Vec<(i32, i32)>> = HashMap::new();
    for n in scope.notes.iter().filter(|n| n.placement.is_none()) {
        notes.entry(n.href.as_str()).or_default().push((n.start, n.end));
    }
    let anchor = match &request.note_id {
        Some(id) => match anchored(scope, &passages, id) {
            Some(a) => Some(a),
            None => return Vec::new(),
        },
        None => None,
    };
    let windows = anchor.clone().unwrap_or_else(|| {
        let w: Vec<Passage> = passages
            .iter()
            .flat_map(excerpt_windows)
            .filter(|p| p.text.len() >= 28)
            .collect();
        if w.is_empty() { passages.clone() } else { w }
    });
    let pool: Vec<Passage> = match &request.person {
        Some(person) => {
            let r = named(person);
            windows.into_iter().filter(|p| r.contains(take(&p.text, 450))).collect()
        }
        None => windows,
    };
    if pool.is_empty() {
        return Vec::new();
    }
    let limit = match (request.mode.as_str(), request.depth.as_str()) {
        ("quiz", _) => 12,
        (_, "quick") => 4,
        (_, "deep") => 16,
        _ => 9,
    };
    let chosen = anchor.clone().unwrap_or_else(|| {
        if pool.len() <= limit {
            return pool.clone();
        }
        let mut indices: Vec<usize> = (0..limit).map(|i| i * (pool.len() - 1) / (limit - 1)).collect();
        let last_marked = pool.iter().rposition(|p| marked(&notes, p));
        if let Some(m) = last_marked
            && m > 0
            && !indices.contains(&m)
            && let Some(slot) = indices.get_mut(1)
        {
            *slot = m;
        }
        indices.sort_unstable();
        indices.into_iter().filter_map(|i| pool.get(i).cloned()).collect()
    });
    sources_of(scope, &chosen, anchor.is_some(), &notes)
}

fn sources_of(
    scope: &Scope,
    chosen: &[Passage],
    anchored: bool,
    notes: &HashMap<&str, Vec<(i32, i32)>>,
) -> Vec<StudySource> {
    let book = BookNames::new(scope);
    let mut out: Vec<StudySource> = Vec::new();
    for (i, p) in chosen.iter().enumerate() {
        let whole = anchored && i == chosen.len() - 1;
        let quote: Vec<u16> = if whole || p.text.len() <= 450 {
            p.text.clone()
        } else {
            let cut = take(&p.text, 450);
            let mut q = cut
                .iter()
                .rposition(|&c| c == u16::from(b' '))
                .map_or(cut, |at| cut.get(..at).unwrap_or(cut))
                .to_vec();
            while q.last().is_some_and(|c| (0xD800..=0xDBFF).contains(c)) {
                q.pop();
            }
            q
        };
        let end = p.end.min(p.start + int(quote.len()));
        let within = |hit: &&Hit| {
            let passage = scope.passages.get(hit.passage).filter(|passage| passage.href == p.href);
            passage.is_some_and(|passage| (p.start..end).contains(&(passage.start + int(hit.at))))
        };
        let mut names: Vec<String> = Vec::new();
        for hit in book.people().filter(within) {
            if !names.contains(&hit.name) && index_of(&quote, &u(&hit.name)).is_some() {
                names.push(hit.name.clone());
            }
        }
        names.truncate(NAMES);
        let source = StudySource {
            chapter: p.chapter.max(0),
            href: p.href.clone(),
            start: p.start,
            end,
            quote: string(&quote),
            names,
            highlighted: marked(notes, p),
            chapter_title: None,
        };
        if !out
            .iter()
            .any(|s| s.href == source.href && s.start == source.start && s.end == source.end)
        {
            out.push(source);
        }
    }
    out
}
