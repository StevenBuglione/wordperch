use std::collections::{HashMap, HashSet};

use serde::Serialize;

use super::names::NameIndex;
use super::scope::{Passage, Scope};
use wordperch_core::numeric::{Approx, Saturate};
use wordperch_core::reading::Failure;
use wordperch_core::utf16;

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
        });
    };
    let book = NameIndex::new(&scope.passages);
    let totals = tally(book.hits.iter().map(|h| h.name.as_str()));
    let total: HashMap<&str, i32> = totals.iter().copied().collect();
    let mut firsts: HashMap<&str, i32> = HashMap::new();
    for h in &book.hits {
        if let Some(p) = scope.passages.get(h.passage).filter(|p| p.chapter > 0) {
            firsts.entry(h.name.as_str()).or_insert(p.chapter);
        }
    }
    let (keep, chapter) = scoped(scope, kind, href, from, to);
    let here = if kind == "book" {
        totals
    } else {
        tally(
            book.hits
                .iter()
                .filter(|h| scope.passages.get(h.passage).is_some_and(&keep))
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
            first_chapter: firsts.get(name).copied().unwrap_or(0),
        })
        .collect();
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
    person_in(scope, &NameIndex::new(&scope.passages), name)
}

pub(crate) fn person_in(scope: &Scope, book: &NameIndex, name: &str) -> XrayPerson {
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
    let mine: Vec<&super::names::Hit> = book.hits.iter().filter(|h| h.name == name).collect();
    let Some(first) = mine.first() else { return person };
    let mut chapters = vec![0; usize::try_from(up_to).unwrap_or(0)];
    for h in &mine {
        let Some(c) = chapter_of(scope, h) else {
            continue;
        };
        if (1..=up_to).contains(&c)
            && let Some(slot) = usize::try_from(c - 1).ok().and_then(|i| chapters.get_mut(i))
        {
            *slot += 1;
        }
    }
    person.kind = book.kind(name);
    person.total = crate::rules::text::int(mine.len());
    person.first_chapter = chapter_of(scope, first).filter(|&chapter| scope.prints(chapter));
    person.chapters = chapters;
    person.connections = connections(book, name, &mine);
    person.moments = moments(scope, &mine);
    person
}

fn chapter_of(scope: &Scope, h: &super::names::Hit) -> Option<i32> {
    scope.passages.get(h.passage).map(|p| p.chapter)
}

fn connections(book: &NameIndex, name: &str, mine: &[&super::names::Hit]) -> Vec<XrayLink> {
    let with_me: HashSet<usize> = mine.iter().map(|h| h.passage).collect();
    let beside = book
        .hits
        .iter()
        .filter(|h| with_me.contains(&h.passage) && h.name != name);
    let mut counted: HashSet<(&str, usize)> = HashSet::new();
    let once = beside.filter(|h| counted.insert((h.name.as_str(), h.passage)));
    let together = tally(once.map(|h| h.name.as_str()));
    let totals: HashMap<&str, i32> = tally(book.hits.iter().map(|h| h.name.as_str())).into_iter().collect();
    let mut links: Vec<XrayLink> = together
        .into_iter()
        .filter(|(other, shared)| *shared >= 2 && totals.get(other).is_some_and(|&total| total >= 3))
        .map(|(other, together)| XrayLink {
            name: other.to_owned(),
            together,
        })
        .collect();
    links.sort_by_key(|l| std::cmp::Reverse(l.together));
    links.truncate(8);
    links
}

fn moments(scope: &Scope, mine: &[&super::names::Hit]) -> Vec<XrayMoment> {
    let mut by_chapter: Vec<&super::names::Hit> = Vec::new();
    for &h in mine {
        if !by_chapter.iter().any(|b| chapter_of(scope, b) == chapter_of(scope, h)) {
            by_chapter.push(h);
        }
    }
    let picked: Vec<&super::names::Hit> = if by_chapter.len() <= 5 {
        by_chapter
    } else {
        let mut out: Vec<&super::names::Hit> = Vec::new();
        for i in 0..5 {
            let at: usize = (f64::from(i) * Approx::<f64>::approx(by_chapter.len() - 1) / 4.0).saturate();
            let Some(&hit) = by_chapter.get(at) else {
                continue;
            };
            if !out.iter().any(|o| std::ptr::eq(*o, hit)) {
                out.push(hit);
            }
        }
        out
    };
    picked
        .into_iter()
        .filter_map(|h| {
            let p = scope.passages.get(h.passage)?;
            let (line, start, end) = super::debrief::quoted(p, h.at, 160);
            Some(XrayMoment {
                chapter: p.chapter.max(0),
                quote: crate::rules::text::string(&line),
                href: p.href.clone(),
                start,
                end,
            })
        })
        .collect()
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
            numbered: true,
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
        assert_eq!(people_matching(&scope, "Morrow", "b1", "The Lantern"), []);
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
            numbered: true,
            passages: further,
            notes: Vec::new(),
        };
        let morrow = people_matching(&further, "morrow", "b1", "The Lantern");
        assert!(!morrow.is_empty() && morrow.iter().all(|p| p.name.ends_with("Morrow")));
        assert_eq!(people_matching(&Scope::default(), "wren", "b1", "The Lantern"), []);
    }
}
