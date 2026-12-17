//! X-Ray's index (Kotlin `assistant/Xray.kt`'s `xrayIndex`): the people and places met so far, counted in the page,
//! the chapter or the book, most mentioned first. Built only from the reader's scope, so nothing past their place.

use std::collections::HashMap;

use serde::Serialize;

use super::names::NameIndex;
use super::scope::{Passage, Scope};
use crate::kotlin;
use crate::reading::Failure;

/// `XrayEntry`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct XrayEntry {
    pub name: String,
    pub kind: &'static str,
    pub mentions: i32,
    pub total: i32,
    pub first_chapter: i32,
}

/// `XrayIndex`, as Ktor writes it (`behind` is set by the caller).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct XrayIndex {
    pub up_to: Option<i32>,
    pub scope: &'static str,
    pub chapter: Option<i32>,
    pub entries: Vec<XrayEntry>,
    pub behind: bool,
}

/// Counts in first-seen order, as Kotlin's `groupingBy { }.eachCount()` keeps them.
pub(crate) fn tally<'a>(names: impl Iterator<Item = &'a str>) -> Vec<(&'a str, i32)> {
    let mut order: Vec<(&str, i32)> = Vec::new();
    let mut at: HashMap<&str, usize> = HashMap::new();
    for name in names {
        if let Some(&i) = at.get(name) {
            order[i].1 += 1;
        } else {
            at.insert(name, order.len());
            order.push((name, 1));
        }
    }
    order
}

/// Whether a passage is in the scope asked for.
type Keep<'a> = Box<dyn Fn(&Passage) -> bool + 'a>;

/// `scopedPassages`' test for one passage, and the chapter the scope is in.
fn scoped<'a>(
    scope: &'a Scope,
    which: &str,
    href: Option<&str>,
    from: Option<i32>,
    to: Option<i32>,
) -> (Keep<'a>, Option<i32>) {
    let Some(href) = href.filter(|_| which != "book") else {
        return (Box::new(|_| true), None);
    };
    let Some(chapter) = scope.passages.iter().find(|p| p.href == href).map(|p| p.chapter) else {
        return (Box::new(|_| false), None);
    };
    if which == "chapter" {
        return (Box::new(move |p| p.chapter == chapter), Some(chapter));
    }
    let href = href.to_owned();
    let (from, to) = (from.unwrap_or(0), to.unwrap_or(i32::MAX));
    (
        Box::new(move |p| p.href == href && p.end > from && p.start < to),
        Some(chapter),
    )
}

/// `xrayIndex`: `invalid_xray` for a scope other than `page`, `chapter` or `book`.
pub fn xray_index(
    scope: &Scope,
    which: &str,
    href: Option<&str>,
    from: Option<i32>,
    to: Option<i32>,
) -> Result<XrayIndex, Failure> {
    let kind = ["page", "chapter", "book"]
        .into_iter()
        .find(|k| *k == which)
        .ok_or(Failure("invalid_xray"))?;
    let Some(up_to) = scope.up_to else {
        return Ok(XrayIndex {
            up_to: None,
            scope: kind,
            chapter: None,
            entries: Vec::new(),
            behind: false,
        });
    };
    let book = NameIndex::new(&scope.passages);
    let totals = tally(book.hits.iter().map(|h| h.name.as_str()));
    let total: HashMap<&str, i32> = totals.iter().copied().collect();
    let mut firsts: HashMap<&str, i32> = HashMap::new();
    for h in &book.hits {
        firsts
            .entry(h.name.as_str())
            .or_insert(scope.passages[h.passage].chapter);
    }
    let (keep, chapter) = scoped(scope, kind, href, from, to);
    let here = if kind == "book" {
        totals
    } else {
        tally(
            book.hits
                .iter()
                .filter(|h| keep(&scope.passages[h.passage]))
                .map(|h| h.name.as_str()),
        )
    };
    let mut entries: Vec<XrayEntry> = here
        .into_iter()
        .filter(|(name, _)| total.get(name).is_some_and(|&n| n >= 3))
        .map(|(name, n)| XrayEntry {
            name: name.to_owned(),
            kind: book.kind(name),
            mentions: n,
            total: total.get(name).copied().unwrap_or(n),
            first_chapter: firsts.get(name).copied().unwrap_or(1),
        })
        .collect();
    entries.sort_by(|a, b| {
        b.mentions
            .cmp(&a.mentions)
            .then_with(|| kotlin::compare(&a.name, &b.name))
    });
    entries.truncate(60);
    Ok(XrayIndex {
        up_to: Some(up_to),
        scope: kind,
        chapter,
        entries,
        behind: false,
    })
}
