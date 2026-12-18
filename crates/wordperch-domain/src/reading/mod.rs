//! The reading rules, as pure functions over the rows the caller reads: anchors and coverage, carrying things between
//! editions, the reader's confirmed reach and its spoiler fence, the evidence writer, checkpoint saves, Kavita's place
//! and chapter completion.
//!
//! Offsets are 32-bit integers counting UTF-16 code units, so a function that takes text takes `&str` and measures it
//! in UTF-16 code units. Fixed golden vectors pin every rule: `tests/fixtures/reading.json` (anchors, coverage and the
//! edition map) and `tests/fixtures/reading-rules/*.json`.

pub mod anchor;
pub mod chapters;
pub mod checkpoint;
pub mod coverage;
pub mod edition_map;
pub mod evidence;
pub mod kavita;
pub mod reach;
pub mod shared;

use crate::utf16;

/// A refusal a reader sees: the reason code the API sends, such as `invalid_anchor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Failure(pub &'static str);

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for Failure {}

/// One confirmed reading range a reader has in a section (`confirmed_reading_range`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmedRange {
    pub href: String,
    pub start: i32,
    pub end: i32,
}

/// Text as the UTF-16 code units offsets index.
pub fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// The length in UTF-16 code units, as a 32-bit offset.
pub(crate) fn length(units: &[u16]) -> i32 {
    i32::try_from(units.len()).unwrap_or(i32::MAX)
}

/// A 32-bit offset as an index, when it is not negative.
pub(crate) fn at(offset: i32) -> usize {
    usize::try_from(offset).unwrap_or(0)
}

/// A whitespace character to a Java regex's `\s`: only ASCII space, tab, line feed, vertical tab, form feed and
/// carriage return, so `\S+` runs are split at nothing else.
pub(crate) fn is_regex_space(unit: u16) -> bool {
    matches!(unit, 0x20 | 0x09..=0x0D)
}

/// How many `\S+` runs (Java regex) there are in `units`.
pub(crate) fn visible_runs(units: &[u16]) -> usize {
    units
        .split(|unit| is_regex_space(*unit))
        .filter(|run| !run.is_empty())
        .count()
}

/// One UTF-16 code unit as [`crate::utf16::is_whitespace`] sees it: half a surrogate pair is not whitespace.
pub(crate) fn unit_is_whitespace(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(utf16::is_whitespace)
}

/// Blank ([`crate::utf16::is_blank`]) on UTF-16 code units.
pub(crate) fn is_blank(units: &[u16]) -> bool {
    units.iter().all(|unit| unit_is_whitespace(*unit))
}
