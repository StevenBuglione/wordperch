use serde::Serialize;
use wordperch_content::contents::{Contents, Entry};
use wordperch_core::reading::at;
use wordperch_reading_api::printed::Begins;

use super::returning::Spot;
use super::scope::{Passage, Scope, paragraphs};
use super::text::{int, trimmed};

mod names;
mod printed;

pub use names::{Name, Names};
use printed::printed;

pub const RULE: i64 = 1;
const DEEPEST: u8 = 2;
const FEWEST: usize = 2;
const SHORTEST: usize = 2;
const SPACE: u16 = 0x20;
const LINE: u16 = 0x0A;

type At = (usize, usize);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Chapter {
    pub number: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Division {
    at: At,
    chapter: Option<Chapter>,
}

#[derive(Debug, Clone, Default)]
pub struct Numbers<'a> {
    contents: Option<&'a Contents>,
    divisions: Vec<Division>,
}

fn increasing(numbers: &[i32]) -> bool {
    let (Some(first), Some(last)) = (numbers.first(), numbers.last()) else {
        return false;
    };
    numbers.is_sorted_by(|a, b| a < b) && last - first <= int(numbers.len()) * 2
}

fn numbered(entries: &[(At, &Entry)]) -> Option<u8> {
    let own = |depth: u8| entries.iter().filter(move |(_, entry)| entry.depth == depth);
    let found = |depth: u8| own(depth).filter_map(|(_, entry)| printed(&entry.title));
    let mostly = |depth: &u8| {
        let found = found(*depth).count();
        found >= FEWEST && found * 2 >= own(*depth).count()
    };
    let depths: Vec<u8> = (0..=DEEPEST).filter(mostly).collect();
    let called = |depth: &&u8| found(**depth).all(|title| title.called);
    let depth = match depths.as_slice() {
        [only] => *only,
        several => {
            let mut called = several.iter().filter(called);
            called.next().filter(|_| called.next().is_none()).copied()?
        }
    };
    let numbers: Vec<i32> = found(depth).map(|title| title.number).collect();
    increasing(&numbers).then_some(depth)
}

fn divisions(entries: &[(At, &Entry)]) -> Vec<Division> {
    let Some(depth) = numbered(entries) else {
        return Vec::new();
    };
    let shown: Vec<_> = entries.iter().filter(|(_, entry)| entry.depth <= depth).collect();
    let same = shown.chunk_by(|a, b| a.0 == b.0).filter_map(|same| {
        let own = same.iter().filter(|(_, entry)| entry.depth == depth);
        let mut found = own.filter_map(|(_, entry)| printed(&entry.title));
        let only = found.next().filter(|_| found.next().is_none());
        Some(Division {
            at: same.first()?.0,
            chapter: only.map(|title| Chapter {
                number: title.number,
                title: title.name,
            }),
        })
    });
    same.collect()
}

impl<'a> Numbers<'a> {
    pub fn of(contents: Option<&'a Contents>) -> Self {
        let placed = |entry: &'a Entry| Some(((contents?.section(&entry.href)?, entry.offset), entry));
        let entries = contents.map_or(&[][..], Contents::entries);
        let mut entries: Vec<(At, &Entry)> = entries.iter().filter_map(placed).collect();
        entries.sort_by_key(|(at, _)| *at);
        Self {
            contents,
            divisions: divisions(&entries),
        }
    }

    pub const fn is_empty(&self) -> bool {
        self.divisions.is_empty()
    }

    fn division(&self, href: &str, offset: i32) -> Option<&Division> {
        if self.is_empty() {
            return None;
        }
        let place = (self.contents?.section(href)?, usize::try_from(offset).ok()?);
        let after = self.divisions.partition_point(|division| division.at <= place);
        self.divisions.get(after.checked_sub(1)?)
    }

    pub fn begins(&self) -> Vec<(String, i32, Option<i32>)> {
        let number = |division: &Division| division.chapter.as_ref().map(|chapter| chapter.number);
        let mut begins = Vec::new();
        for (section, href) in self
            .contents
            .iter()
            .flat_map(|contents| contents.sections().iter().enumerate())
        {
            if self.is_empty() {
                break;
            }
            let after = self.divisions.partition_point(|division| division.at.0 < section);
            let own = self
                .divisions
                .iter()
                .skip(after)
                .take_while(|division| division.at.0 == section);
            let own: Vec<_> = own.map(|own| (int(own.at.1), number(own))).collect();
            if own.first().is_none_or(|(offset, _)| *offset > 0) {
                let before = after.checked_sub(1).and_then(|at| self.divisions.get(at));
                begins.push((href.clone(), 0, before.and_then(number)));
            }
            begins.extend(own.into_iter().map(|(offset, number)| (href.clone(), offset, number)));
        }
        begins
    }

    pub fn chapters(&self) -> Vec<Begins> {
        let begins = self.begins().into_iter();
        begins
            .map(|(href, offset, number)| Begins { href, offset, number })
            .collect()
    }

    pub fn at(&self, href: &str, offset: i32) -> Option<&Chapter> {
        self.division(href, offset)?.chapter.as_ref()
    }

    pub fn holding(&self, href: &str, start: i32, end: i32) -> i32 {
        let first = self.division(href, start);
        let last = self.division(href, (end - 1).max(start));
        let whole = first.filter(|first| last.is_some_and(|last| last.at == first.at));
        whole
            .and_then(|division| division.chapter.as_ref())
            .map_or(0, |chapter| chapter.number)
    }

    pub fn put(&self, spot: &mut Spot) {
        spot.chapter = self.holding(&spot.href, spot.start, spot.end);
    }

    pub fn newest(&self, limit: &Scope) -> Option<i32> {
        self.read(limit, None).last().map(|chapter| chapter.number)
    }

    fn cut(&self, passage: &Passage) -> Vec<Passage> {
        let section = self.contents.and_then(|contents| contents.section(&passage.href));
        let begins = self.divisions.iter().filter(|division| Some(division.at.0) == section);
        let begins = begins.filter_map(|division| int(division.at.1).checked_sub(passage.start));
        let inside = begins.filter_map(|at| usize::try_from(at).ok().filter(|at| *at > 0));
        let mut cuts: Vec<usize> = inside.filter(|at| *at < passage.text.len()).collect();
        cuts.dedup();
        let mut pieces = Vec::new();
        for (from, to) in [0].iter().chain(&cuts).zip(cuts.iter().chain([&passage.text.len()])) {
            pieces.extend(piece(passage, *from, *to));
        }
        for piece in &mut pieces {
            piece.chapter = self.holding(&piece.href, piece.start, piece.end);
        }
        pieces
    }

    pub fn scope(&self, limit: &Scope, place: Option<(&str, i32)>) -> Scope {
        let now = place.and_then(|(href, offset)| self.at(href, offset));
        let ended = place.map_or(0, |_| 1);
        let after = || self.newest(limit).map(|newest| newest + ended);
        Scope {
            up_to: now.map(|now| now.number).or_else(after),
            numbered: !self.is_empty(),
            passages: limit.passages.iter().flat_map(|passage| self.cut(passage)).collect(),
            notes: limit.notes.clone(),
        }
    }

    pub fn read(&self, limit: &Scope, place: Option<(&str, i32)>) -> Vec<Chapter> {
        let last = limit.passages.last();
        let last = last.map(|passage| (passage.href.as_str(), (passage.end - 1).max(passage.start)));
        let reached = place.or(last).and_then(|(href, offset)| {
            let section = self.contents?.section(href)?;
            Some((section, usize::try_from(offset).ok()?))
        });
        let begun = |division: &&Division| reached.is_some_and(|reached| division.at <= reached);
        let begun = self.divisions.iter().take_while(begun);
        begun.filter_map(|division| division.chapter.clone()).collect()
    }
}

fn piece(passage: &Passage, from: usize, to: usize) -> Option<Passage> {
    let raw = passage.text.get(from..to)?;
    let (lead, tail) = trimmed(raw);
    let text = raw.get(lead..tail).filter(|text| text.len() >= SHORTEST)?;
    let start = passage.start + int(from + lead);
    Some(Passage {
        chapter: passage.chapter,
        href: passage.href.clone(),
        start,
        end: start + int(text.len()),
        text: text.to_vec(),
    })
}

pub(super) fn in_paragraphs(limit: &Scope) -> Scope {
    let mut whole: Vec<Passage> = Vec::new();
    for passage in &limit.passages {
        let gap = |last: &Passage| {
            let end = last.start + int(last.text.len());
            usize::try_from(passage.start - end).ok()
        };
        let last = whole.last_mut().filter(|last| last.href == passage.href);
        if let Some((last, gap)) = last.and_then(|last| gap(last).map(|gap| (last, gap))) {
            let filled = if gap == 1 { SPACE } else { LINE };
            last.text.extend(std::iter::repeat_n(filled, gap));
            last.text.extend(&passage.text);
        } else {
            whole.push(passage.clone());
        }
    }
    let cut = |passage: &Passage| {
        let spans = paragraphs(&passage.text).into_iter();
        let pieces = spans.filter_map(|(from, to)| piece(passage, at(from), at(to)));
        pieces.collect::<Vec<_>>()
    };
    Scope {
        up_to: limit.up_to,
        numbered: limit.numbered,
        passages: whole.iter().flat_map(cut).collect(),
        notes: limit.notes.clone(),
    }
}

#[cfg(test)]
#[path = "numbers/tests.rs"]
pub(in crate::rules) mod tests;
