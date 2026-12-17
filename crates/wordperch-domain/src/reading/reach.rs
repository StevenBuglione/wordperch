//! How far the reader's gap-free reading reaches, and the spoiler fence it draws (`reading/ReadingEvidence.kt`
//! `confirmedReach`, `ConfirmedReach`, `placeAhead`, `countReadToPlace`). Pinned by
//! `tests/fixtures/reading-rules/reach.json`.
//!
//! Only text read from the start of each section counts, and every earlier section must be read through: a seek or a
//! jump grants nothing. The one allowance is front matter: a short section (a dedication, a copyright page) before the
//! first section the reader read any of counts as passed, since "Start reading" skips it.

use std::collections::{HashMap, HashSet};

use super::anchor::valid_offsets;
use super::kavita::ReadPlace;
use super::{ConfirmedRange, Failure, at, is_blank, length, units, visible_runs};

/// A section at most this many words long, before the first section read, counts as passed.
pub const FRONT_MATTER_WORDS: usize = 300;

/// How much further a saved place must be, in the section the reach stops in, for the catch-up to be offered.
const AHEAD_UNITS: i32 = 200;

/// A section with readable text, in reading order, and where its text ends (`EvidenceSection`): from
/// `SELECT href, max(end_utf16) FROM reading_block WHERE edition_id=? GROUP BY href ORDER BY min(spine_index)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceSection {
    pub href: String,
    pub end: i32,
}

/// What a client is told of the reach (`ReadingReach`): the section and offset, or `done` for the whole book.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReadingReach {
    pub href: Option<String>,
    pub offset: i32,
    pub done: bool,
}

/// How far the reader's gap-free reading reaches (`ConfirmedReach`): the section it stops in (`index`, or the
/// section count when every section is read) and the offset there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmedReach {
    sections: Vec<EvidenceSection>,
    pub index: usize,
    pub offset: i32,
}

impl ConfirmedReach {
    /// `confirmedReach`: the reach over `sections`, given all the reader's confirmed `ranges` in the edition. `text`
    /// reads a section's text, only for a section that may be front matter.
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

    /// Whether every section is read.
    pub fn done(&self) -> bool {
        self.index >= self.sections.len()
    }

    /// The reader's confirmed prefix of `href`: all of it, some, or none.
    pub fn prefix(&self, href: &str) -> i32 {
        match self.sections.iter().position(|s| s.href == href) {
            Some(i) if i < self.index => self.sections[i].end,
            Some(i) if i == self.index => self.offset,
            _ => 0,
        }
    }

    /// The place it reaches, for scoping answers; `None` when nothing is read yet.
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
        Some(ReadPlace::new(self.sections[self.index].href.clone(), self.offset, 0))
    }

    /// `view`: the reach as a client is told it.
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

/// Front matter: at most [`FRONT_MATTER_WORDS`] `\S+` runs.
fn is_front_matter(text: &str) -> bool {
    visible_runs(&units(text)) <= FRONT_MATTER_WORDS
}

/// `placeAhead`: whether the reader's saved place (`href`, `offset`) is further on than what they've read, so the
/// catch-up can be offered. `hrefs` are the edition's sections in reading order (`reading_resource` by rowid).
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

/// `countReadToPlace`: the reader says they've read everything before their saved place. The ranges to save (each
/// merged with what is saved, as `saveRange` does), from the start of each section in reading order up to the place:
/// never past it, never inside a surrogate pair, and none for blank text. A place in no section of `hrefs` counts every
/// section. Refused `reading_place_required` without a place; recount the reach afterwards.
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
        if end > 0 && !is_blank(&text[..at(end)]) {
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
