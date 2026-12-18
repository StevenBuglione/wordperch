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

/// `PersonResult`: a person or place in one of the reader's books, with mentions up to where they are.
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

/// `peopleMatching`: the people and places met so far in one book (its `scope` ends at the reader's place) whose
/// names hold `q`, case aside as Kotlin's `contains(q, ignoreCase = true)` sets it aside.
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

/// `XrayLink`: someone named in the same paragraphs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct XrayLink {
    pub name: String,
    pub together: i32,
}

/// `XrayMoment`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct XrayMoment {
    pub chapter: i32,
    pub quote: String,
    pub href: String,
    pub start: i32,
    pub end: i32,
}

/// `XrayPerson` without its `about` and `offer`, which the caller adds.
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

/// `xrayPerson`: mentions chapter by chapter, who they're with, and moments, all up to the reader's place.
pub fn xray_person(scope: &Scope, name: &str) -> XrayPerson {
    let mut person = XrayPerson {
        name: name.to_owned(),
        kind: "person",
        up_to: None,
        total: 0,
        first_chapter: None,
        chapters: Vec::new(),
        connections: Vec::new(),
        moments: Vec::new(),
    };
    let Some(up_to) = scope.up_to else { return person };
    person.up_to = Some(up_to);
    let book = NameIndex::new(&scope.passages);
    let mine: Vec<&super::names::Hit> = book.hits.iter().filter(|h| h.name == name).collect();
    let Some(first) = mine.first() else { return person };
    let mut chapters = vec![0; usize::try_from(up_to).unwrap_or(0)];
    for h in &mine {
        let c = scope.passages[h.passage].chapter;
        if (1..=up_to).contains(&c) {
            chapters[usize::try_from(c - 1).unwrap_or(0)] += 1;
        }
    }
    let with_me: Vec<usize> = mine.iter().map(|h| h.passage).collect();
    let mut together: Vec<(&str, Vec<usize>)> = Vec::new();
    for h in book
        .hits
        .iter()
        .filter(|h| with_me.contains(&h.passage) && h.name != name)
    {
        match together.iter_mut().find(|(n, _)| *n == h.name) {
            Some((_, list)) => {
                if !list.contains(&h.passage) {
                    list.push(h.passage);
                }
            }
            None => together.push((h.name.as_str(), vec![h.passage])),
        }
    }
    let total = |other: &str| book.hits.iter().filter(|h| h.name == other).count();
    let mut links: Vec<XrayLink> = together
        .into_iter()
        .filter(|(other, list)| list.len() >= 2 && total(other) >= 3)
        .map(|(other, list)| XrayLink {
            name: other.to_owned(),
            together: crate::intelligence::text::int(list.len()),
        })
        .collect();
    links.sort_by_key(|l| std::cmp::Reverse(l.together));
    links.truncate(8);
    let mut by_chapter: Vec<&super::names::Hit> = Vec::new();
    for h in &mine {
        if !by_chapter
            .iter()
            .any(|b| scope.passages[b.passage].chapter == scope.passages[h.passage].chapter)
        {
            by_chapter.push(h);
        }
    }
    let picked: Vec<&super::names::Hit> = if by_chapter.len() <= 5 {
        by_chapter
    } else {
        let mut out: Vec<&super::names::Hit> = Vec::new();
        for i in 0..5 {
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                clippy::cast_precision_loss,
                reason = "a small index"
            )]
            let at = (f64::from(i) * (by_chapter.len() - 1) as f64 / 4.0) as usize;
            if !out.iter().any(|o| std::ptr::eq(*o, by_chapter[at])) {
                out.push(by_chapter[at]);
            }
        }
        out
    };
    person.moments = picked
        .into_iter()
        .map(|h| {
            let p = &scope.passages[h.passage];
            let (line, start, end) = super::debrief::quoted(p, h.at, 160);
            XrayMoment {
                chapter: p.chapter,
                quote: crate::intelligence::text::string(&line),
                href: p.href.clone(),
                start,
                end,
            }
        })
        .collect();
    person.kind = book.kind(name);
    person.total = crate::intelligence::text::int(mine.len());
    person.first_chapter = Some(scope.passages[first.passage].chapter);
    person.chapters = chapters;
    person.connections = links;
    person
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passage(chapter: i32, href: &str, start: i32, end: i32, text: &str) -> Passage {
        Passage {
            chapter,
            href: href.to_owned(),
            start,
            end,
            text: text.encode_utf16().collect(),
        }
    }

    /// `XrayTest`'s reading: up to Chapter 3. "Morrow" is first met in Chapter 4, which isn't here.
    fn passages() -> Vec<Passage> {
        vec![
            passage(
                1,
                "c1.xhtml",
                0,
                120,
                "Wren Hale kept the lantern at Saltmere. Every night Wren climbed the stair while the harbour slept.",
            ),
            passage(
                1,
                "c1.xhtml",
                121,
                220,
                "Old Tobias Finch watched her from the quay. Tobias had kept the light before her.",
            ),
            passage(
                2,
                "c2.xhtml",
                0,
                100,
                "A storm came in from Greyhaven. Wren and Tobias carried oil up the stair together.",
            ),
            passage(
                2,
                "c2.xhtml",
                101,
                200,
                "In Saltmere the boats stayed in. The night was long, and the lantern held.",
            ),
            passage(
                3,
                "c3.xhtml",
                0,
                110,
                "Tobias Finch told Wren about the ships lost off Greyhaven. Wren listened, and said nothing.",
            ),
            passage(
                3,
                "c3.xhtml",
                111,
                190,
                "By morning Wren Hale had made up her mind to stay in Saltmere.",
            ),
        ]
    }

    #[test]
    fn search_finds_only_people_met_so_far() {
        let scope = Scope {
            up_to: Some(3),
            passages: passages(),
            notes: Vec::new(),
        };
        let wren = people_matching(&scope, "wren", "b1", "The Lantern");
        assert_eq!(wren.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Wren Hale"]);
        assert_eq!((wren[0].mentions, wren[0].first_chapter), (6, 1));
        assert_eq!(
            (wren[0].book_id.as_str(), wren[0].book_title.as_str()),
            ("b1", "The Lantern")
        );
        // Morrow is first met in Chapter 4, past the reader's place: not found, and not counted.
        assert_eq!(people_matching(&scope, "Morrow", "b1", "The Lantern"), []);
        // Once the reader has read Chapter 4, Morrow is there.
        let mut further = scope.passages.clone();
        further.push(passage(
            4,
            "c4.xhtml",
            0,
            120,
            "Captain Morrow came ashore at Saltmere. Morrow asked for Wren, and Wren told Morrow to wait.",
        ));
        let further = Scope {
            up_to: Some(4),
            passages: further,
            notes: Vec::new(),
        };
        let morrow = people_matching(&further, "morrow", "b1", "The Lantern");
        assert!(!morrow.is_empty() && morrow.iter().all(|p| p.name.ends_with("Morrow")));
        // No scope, no one.
        assert_eq!(people_matching(&Scope::default(), "wren", "b1", "The Lantern"), []);
    }
}
