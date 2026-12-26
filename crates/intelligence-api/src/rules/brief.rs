use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use super::book_names::BookNames;
use super::debrief::quoted;
use super::recap::chapter_title;
use super::scope::{Passage, Scope};
use super::text::{is_space, string};
use super::xray::tally;
use wordperch_core::utf16;

const TEXT: usize = 6_000;
const PAGE: usize = 1_500;
const MOST_CHAPTERS: usize = 60;
const MOST_NAMES: usize = 22;
const QUOTE: usize = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Near {
    pub at: usize,
    pub chapters: i32,
}

pub fn joined(passages: &[Passage], most: usize) -> String {
    let mut whole: Vec<u16> = Vec::new();
    for passage in passages {
        if !whole.is_empty() {
            whole.extend([0x0A, 0x0A]);
        }
        whole.extend_from_slice(&passage.text);
    }
    let from = whole.len().saturating_sub(most);
    let kept = whole.get(from..).unwrap_or_default();
    if from == 0 {
        return string(kept);
    }
    let splits = kept.first().is_some_and(|unit| matches!(unit, 0xDC00..=0xDFFF));
    let word = kept.iter().position(|&unit| is_space(unit)).map(|space| space + 1);
    let word = word.filter(|&start| start < kept.len());
    string(kept.get(word.unwrap_or(usize::from(splits))..).unwrap_or_default())
}

pub(super) fn within(passages: &[Passage], most: usize) -> usize {
    let mut left = most;
    let kept = passages.iter().rev().take_while(|passage| {
        let fits = left > 0;
        left = left.saturating_sub(passage.text.len() + 2);
        fits
    });
    kept.count()
}

pub(super) fn named(scope: &Scope, chapter: i32) -> String {
    chapter_title(scope, chapter).map_or_else(
        || format!("chapter {chapter}"),
        |title| format!("chapter {chapter}, {title}"),
    )
}

pub(super) fn place(scope: &Scope, here: i32, up_to: i32, total: i32) -> String {
    let total = total.max(up_to);
    let at = named(scope, here);
    if here < up_to {
        return format!(
            "They are at {at}, of {total} chapters. They had already read as far as {}.",
            named(scope, up_to)
        );
    }
    format!("They are at {at}, of {total} chapters. That is as far as they have read.")
}

fn chapters(scope: &Scope, up_to: i32) -> Option<String> {
    let titled: Vec<String> = (1..=up_to)
        .rev()
        .filter_map(|chapter| Some(format!("{chapter}. {}", chapter_title(scope, chapter)?)))
        .take(MOST_CHAPTERS)
        .collect();
    let listed: Vec<String> = titled.into_iter().rev().collect();
    (!listed.is_empty()).then(|| listed.join("\n"))
}

struct Named<'a> {
    called: &'a str,
    mentions: i32,
    near: bool,
    first: (usize, usize),
    last: usize,
    within: HashSet<usize>,
}

fn names<'a>(scope: &Scope, index: &'a BookNames, page: std::ops::Range<usize>) -> Vec<Named<'a>> {
    let mut all: Vec<Named<'a>> = tally(index.hits.iter().map(|hit| hit.name.as_str()))
        .into_iter()
        .map(|(name, mentions)| Named {
            called: name,
            mentions,
            near: false,
            first: (0, 0),
            last: 0,
            within: HashSet::new(),
        })
        .collect();
    let at: HashMap<&str, usize> = all.iter().enumerate().map(|(i, one)| (one.called, i)).collect();
    for hit in index.hits.iter().filter(|hit| hit.passage < scope.passages.len()) {
        let Some(one) = at.get(hit.name.as_str()).and_then(|&i| all.get_mut(i)) else {
            continue;
        };
        if one.within.is_empty() {
            one.first = (hit.passage, hit.at);
        }
        one.near |= page.contains(&hit.passage);
        one.last = hit.passage;
        one.within.insert(hit.passage);
    }
    all.sort_by(|a, b| {
        let first = b.near.cmp(&a.near).then(b.mentions.cmp(&a.mentions));
        first.then_with(|| utf16::compare(a.called, b.called))
    });
    all.truncate(MOST_NAMES);
    all
}

fn beside<'a>(one: &Named<'_>, all: &[Named<'a>]) -> Option<&'a str> {
    let others = all.iter().filter(|other| other.called != one.called);
    let shared = others.map(|other| (other.within.intersection(&one.within).count(), other.called));
    let most = shared.filter(|(together, _)| *together >= 2);
    most.max_by(|a, b| a.0.cmp(&b.0).then_with(|| utf16::compare(b.1, a.1)))
        .map(|(_, name)| name)
}

fn in_full(passages: &[Passage], most: usize) -> bool {
    passages.iter().map(|passage| passage.text.len() + 2).sum::<usize>() <= most + 2
}

pub(super) fn people(scope: &Scope, page: std::ops::Range<usize>, most: usize) -> Option<String> {
    if in_full(&scope.passages, most) {
        return None;
    }
    let index = BookNames::new(scope);
    let all = names(scope, &index, page);
    let mut out = String::new();
    for one in &all {
        let (Some(first), Some(last)) = (scope.passages.get(one.first.0), scope.passages.get(one.last)) else {
            continue;
        };
        let _ = write!(out, "- {} ({}), ", one.called, index.kind(one.called));
        let _ = match (first.chapter, last.chapter) {
            (from, to) if from == to => write!(out, "chapter {from}"),
            (from, to) => write!(out, "chapters {from} to {to}"),
        };
        let _ = write!(out, ", {} mentions", one.mentions);
        if let Some(other) = beside(one, &all) {
            let _ = write!(out, ", often with {other}");
        }
        let line = string(&quoted(first, one.first.1, QUOTE).0).replace('\n', " ");
        let _ = writeln!(out, ". First: “{line}”");
    }
    (!out.is_empty()).then(|| out.trim_end().to_owned())
}

pub fn brief(scope: &Scope, Near { at, chapters: total }: Near, title: &str) -> Option<String> {
    let up_to = scope.up_to?;
    let so_far = scope.passages.get(..=at)?;
    let here = so_far.last()?.chapter;
    let near = so_far.len() - within(so_far, PAGE)..so_far.len();
    let kept = so_far.len() - within(so_far, TEXT);
    let text = joined(so_far.get(kept..).unwrap_or_default(), TEXT);
    let mut parts = vec![format!("{title}\n{}", place(scope, here, up_to, total))];
    parts.push(format!("## The words up to where they are\n\n{text}"));
    parts.extend(chapters(scope, up_to).map(|listed| format!("## The chapters they have read or begun\n\n{listed}")));
    parts.extend(people(scope, near, TEXT).map(|listed| format!("## The people and places so far\n\n{listed}")));
    Some(parts.join("\n\n"))
}

#[cfg(test)]
#[path = "brief/tests.rs"]
mod tests;
