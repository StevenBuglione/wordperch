use serde::Serialize;
use wordperch_content::contents::{Contents, Entry};

use super::returning::Spot;
use super::scope::{Passage, Scope};
use super::text::int;

mod printed;

use printed::printed;

const DEEPEST: u8 = 2;
const FEWEST: usize = 2;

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

    pub fn at(&self, href: &str, offset: i32) -> Option<&Chapter> {
        self.division(href, offset)?.chapter.as_ref()
    }

    pub fn same_chapter(&self, one: (&str, i32), other: (&str, i32)) -> bool {
        match (self.division(one.0, one.1), self.division(other.0, other.1)) {
            (Some(first), Some(second)) => first.at == second.at,
            (None, None) => one.0 == other.0,
            _ => false,
        }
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
        let own = |passage: &Passage| self.holding(&passage.href, passage.start, passage.end);
        limit.passages.iter().map(own).max().filter(|newest| *newest > 0)
    }

    pub fn scope(&self, limit: &Scope, place: Option<(&str, i32)>) -> Scope {
        let own = |passage: &Passage| Passage {
            chapter: self.holding(&passage.href, passage.start, passage.end),
            ..passage.clone()
        };
        let passages: Vec<Passage> = limit.passages.iter().map(own).collect();
        let now = place.and_then(|(href, offset)| self.at(href, offset));
        let ended = place.map_or(0, |_| 1);
        let after = || self.newest(limit).map(|newest| newest + ended);
        Scope {
            up_to: now.map(|now| now.number).or_else(after),
            passages,
            notes: limit.notes.clone(),
        }
    }

    pub fn read(&self, numbered: &Scope, place: Option<(&str, i32)>) -> Vec<Chapter> {
        let now = place.and_then(|(href, offset)| self.at(href, offset));
        let every = self.divisions.iter().filter_map(|division| division.chapter.as_ref());
        let begun = |chapter: &&Chapter| {
            now == Some(*chapter)
                || numbered
                    .passages
                    .iter()
                    .any(|passage| passage.chapter == chapter.number)
        };
        every.filter(begun).cloned().collect()
    }
}

#[cfg(test)]
#[path = "numbers/tests.rs"]
pub(in crate::rules) mod tests;
