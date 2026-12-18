//! The reading rules the Kotlin server kept in `shared/core` (`wordperch.reader`) and `reading/`, as pure functions
//! over the rows the caller reads: anchors and coverage, carrying things between editions, the reader's confirmed reach
//! and its spoiler fence, the evidence writer, checkpoint saves, Kavita's place and chapter completion.
//!
//! Offsets are Kotlin `Int`s counting UTF-16 code units, so a function that takes text takes `&str` and measures it
//! as Kotlin does. Golden vectors recorded from Kotlin pin every rule: `tests/fixtures/reading.json` (anchors, coverage
//! and the edition map) and `tests/fixtures/reading-rules/*.json` (made by the Kotlin server's
//! `ReadingRuleVectorsTest`).

pub mod anchor;
pub mod chapters;
pub mod checkpoint;
pub mod coverage;
pub mod edition_map;
pub mod evidence;
pub mod kavita;
pub mod reach;
pub mod shared;

use crate::kotlin;

/// A refusal a reader sees: the reason of Kotlin's `ReaderFailure`, such as `invalid_anchor`.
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

/// Text as the UTF-16 code units Kotlin indexes.
pub fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// Kotlin's `length` of UTF-16 code units, as an `Int`.
pub(crate) fn length(units: &[u16]) -> i32 {
    i32::try_from(units.len()).unwrap_or(i32::MAX)
}

/// A Kotlin `Int` offset as an index, when it is not negative.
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

/// One UTF-16 code unit as Kotlin's `Char.isWhitespace()`: half a surrogate pair is not.
pub(crate) fn unit_is_whitespace(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(kotlin::is_whitespace)
}

/// Kotlin's `isBlank()` on UTF-16 code units.
pub(crate) fn is_blank(units: &[u16]) -> bool {
    units.iter().all(|unit| unit_is_whitespace(*unit))
}
