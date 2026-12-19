use std::collections::{HashMap, HashSet};

use super::anchor::valid_offsets;
use super::kavita::ReadPlace;
use super::{ConfirmedRange, Failure, at, is_blank, length, units, visible_runs};

pub const FRONT_MATTER_WORDS: usize = 300;

const AHEAD_UNITS: i32 = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceSection {
    pub href: String,
    pub end: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReadingReach {
    pub href: Option<String>,
    pub offset: i32,
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmedReach {
    sections: Vec<EvidenceSection>,
    pub index: usize,
    pub offset: i32,
}

impl ConfirmedReach {
    pub fn of<E>(
        sections: Vec<EvidenceSection>,
        ranges: &[ConfirmedRange],
        mut text: impl FnMut(&str) -> Result<String, E>,
    ) -> Result<Self, E> {
        let mut prefixes: HashMap<&str, i32> = HashMap::new();
        let mut touched: HashSet<&str> = HashSet::new();
        for range in ranges {
            touched.insert(&range.href);
            if range.start == 0 {
                let prefix = prefixes.entry(&range.href).or_insert(0);
                *prefix = (*prefix).max(range.end);
            }
        }
        let first_touched = sections.iter().position(|s| touched.contains(s.href.as_str()));
        for (i, section) in sections.iter().enumerate() {
            let prefix = prefixes.get(section.href.as_str()).copied().unwrap_or(0);
            if prefix >= section.end {
                continue;
            }
            if first_touched.is_some_and(|first| i < first) && prefix == 0 && is_front_matter(&text(&section.href)?) {
                continue;
            }
            return Ok(ConfirmedReach {
                sections,
                index: i,
                offset: prefix,
            });
        }
        let index = sections.len();
        Ok(ConfirmedReach {
            sections,
            index,
            offset: 0,
        })
    }

    pub fn done(&self) -> bool {
        self.index >= self.sections.len()
    }

    pub fn prefix(&self, href: &str) -> i32 {
        match self.sections.iter().enumerate().find(|(_, s)| s.href == href) {
            Some((i, section)) if i < self.index => section.end,
            Some((i, _)) if i == self.index => self.offset,
            _ => 0,
        }
    }

    pub fn place(&self) -> Option<ReadPlace> {
        let last = self.sections.last()?;
        if self.done() {
            return Some(ReadPlace {
                href: last.href.clone(),
                offset: last.end,
                at: 0,
                whole: true,
            });
        }
        if self.index == 0 && self.offset == 0 {
            return None;
        }
        Some(ReadPlace::new(
            self.sections.get(self.index)?.href.clone(),
            self.offset,
            0,
        ))
    }

    pub fn view(&self) -> ReadingReach {
        match self.place() {
            None => ReadingReach::default(),
            Some(p) => ReadingReach {
                href: Some(p.href),
                offset: p.offset,
                done: p.whole,
            },
        }
    }
}

fn is_front_matter(text: &str) -> bool {
    visible_runs(&units(text)) <= FRONT_MATTER_WORDS
}

pub fn place_ahead(hrefs: &[String], checkpoint: Option<(&str, i32)>, reach: &ConfirmedReach) -> bool {
    let Some((href, offset)) = checkpoint else {
        return false;
    };
    if reach.done() {
        return false;
    }
    let index_of = |h: &str| {
        hrefs
            .iter()
            .position(|x| x == h)
            .map_or(-1, |i| i64::try_from(i).unwrap_or(i64::MAX))
    };
    let reached = reach.place();
    let reach_index = reached.as_ref().map_or(0, |p| index_of(&p.href));
    let place_index = index_of(href);
    let reach_offset = reached.map_or(0, |p| p.offset);
    place_index > reach_index || (place_index == reach_index && offset > reach_offset.saturating_add(AHEAD_UNITS))
}

pub fn read_to_place<E: From<Failure>>(
    hrefs: &[String],
    place: Option<(&str, i32)>,
    mut text: impl FnMut(&str) -> Result<String, E>,
) -> Result<Vec<ConfirmedRange>, E> {
    let (place_href, place_offset) = place.ok_or(Failure("reading_place_required"))?;
    let mut ranges = Vec::new();
    for href in hrefs {
        let text = units(&text(href)?);
        let len = length(&text);
        let mut end = if href == place_href {
            place_offset.clamp(0, len)
        } else {
            len
        };
        if end > 0 && !valid_offsets(&text, 0, end) {
            end -= 1;
        }
        if end > 0 && !is_blank(text.get(..at(end)).unwrap_or_default()) {
            ranges.push(ConfirmedRange {
                href: href.clone(),
                start: 0,
                end,
            });
        }
        if href == place_href {
            break;
        }
    }
    Ok(ranges)
}
