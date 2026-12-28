use std::collections::HashMap;

use serde::Serialize;

use super::chapter_people::cast::{Cast, Mention};
use super::numbers::in_stored_parts;
use super::scope::{Passage, Scope, unprinted};
use super::text::int;
use known::Known;
use wordperch_core::reading::Failure;
use wordperch_core::utf16;

pub(in crate::rules) mod known;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct XrayEntry {
    pub name: String,
    pub kind: &'static str,
    pub mentions: i32,
    pub total: i32,
    pub first_chapter: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct XrayIndex {
    pub up_to: Option<i32>,
    pub scope: &'static str,
    pub chapter: Option<i32>,
    pub entries: Vec<XrayEntry>,
    pub behind: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub numbered: Option<bool>,
}

pub(crate) fn tally<'a>(names: impl Iterator<Item = &'a str>) -> Vec<(&'a str, i32)> {
    let mut order: Vec<(&str, i32)> = Vec::new();
    let mut at: HashMap<&str, usize> = HashMap::new();
    for name in names {
        let Some(entry) = at.get(name).and_then(|&i| order.get_mut(i)) else {
            at.insert(name, order.len());
            order.push((name, 1));
            continue;
        };
        entry.1 += 1;
    }
    order
}

type Keep<'a> = Box<dyn Fn(&Passage) -> bool + 'a>;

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
    let within = |p: &&Passage| p.href == href && from.is_none_or(|from| p.end > from);
    let first = || scope.passages.iter().find(|p| p.href == href);
    let Some(chapter) = scope.passages.iter().find(within).or_else(first).map(|p| p.chapter) else {
        return (Box::new(|_| false), None);
    };
    let shown = Some(chapter).filter(|&chapter| scope.prints(chapter));
    if which == "chapter" {
        return (Box::new(move |p| p.chapter == chapter), shown);
    }
    let href = href.to_owned();
    let (from, to) = (from.unwrap_or(0), to.unwrap_or(i32::MAX));
    (Box::new(move |p| p.href == href && p.end > from && p.start < to), shown)
}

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
            numbered: None,
        });
    };
    let (keep, chapter) = scoped(scope, kind, href, from, to);
    let cast = Cast::new(scope);
    let known = Known::new(scope, &cast);
    let parts = in_stored_parts(scope).passages;
    let shown: Vec<&Passage> = parts.iter().filter(|part| keep(part)).collect();
    let within = |own: &Passage, at: usize| {
        let place = own.start + int(at);
        let holds = |part: &&Passage| part.href == own.href && part.start <= place && place < part.end;
        shown.iter().any(holds)
    };
    let here = |mention: &&Mention| {
        let own = known.passage(mention);
        kind == "book" || own.is_some_and(|own| within(own, mention.at))
    };
    let entries = known.entries.iter().map(|entry| XrayEntry {
        name: entry.name.clone(),
        kind: entry.kind,
        mentions: int(entry.mentions.iter().filter(here).count()),
        total: int(entry.mentions.len()),
        first_chapter: known.first_numbered(entry),
    });
    let mut entries: Vec<XrayEntry> = entries.filter(|entry| entry.mentions > 0).collect();
    entries.sort_by(|a, b| {
        b.mentions
            .cmp(&a.mentions)
            .then_with(|| utf16::compare(&a.name, &b.name))
    });
    entries.truncate(60);
    Ok(XrayIndex {
        up_to: Some(up_to),
        scope: kind,
        chapter,
        entries,
        behind: false,
        numbered: unprinted(scope.numbered),
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonResult {
    pub name: String,
    pub kind: &'static str,
    pub book_id: String,
    pub book_title: String,
    pub mentions: i32,
    pub first_chapter: i32,
}

pub fn people_matching(scope: &Scope, q: &str, book: &str, title: &str) -> Vec<PersonResult> {
    let wanted: Vec<u16> = q.encode_utf16().collect();
    xray_index(scope, "book", None, None, None)
        .map_or_default(|index| index.entries)
        .into_iter()
        .filter(|e| {
            let name: Vec<u16> = e.name.encode_utf16().collect();
            super::pattern::contains_ignoring_case(&name, &wanted)
        })
        .map(|e| PersonResult {
            name: e.name,
            kind: e.kind,
            book_id: book.to_owned(),
            book_title: title.to_owned(),
            mentions: e.total,
            first_chapter: e.first_chapter,
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct XrayLink {
    pub name: String,
    pub together: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct XrayMoment {
    pub chapter: i32,
    pub quote: String,
    pub href: String,
    pub start: i32,
    pub end: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct XrayPerson {
    pub name: String,
    pub kind: &'static str,
    pub up_to: Option<i32>,
    pub total: i32,
    pub first_chapter: Option<i32>,
    pub chapters: Vec<i32>,
    pub connections: Vec<XrayLink>,
    pub moments: Vec<XrayMoment>,
}

pub fn xray_person(scope: &Scope, name: &str) -> XrayPerson {
    let cast = Cast::new(scope);
    let met = Known::new(scope, &cast).called(name);
    met.unwrap_or_else(|| nobody(scope, name))
}

pub(crate) fn nobody(scope: &Scope, name: &str) -> XrayPerson {
    XrayPerson {
        name: name.to_owned(),
        kind: "person",
        up_to: scope.up_to,
        total: 0,
        first_chapter: None,
        chapters: Vec::new(),
        connections: Vec::new(),
        moments: Vec::new(),
    }
}

#[cfg(test)]
mod tests;
