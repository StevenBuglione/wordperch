pub mod anchor;
pub mod chapters;
pub mod checkpoint;
pub mod coverage;
pub mod edition_map;
pub mod evidence;
pub mod kavita;
pub mod library_place;
pub mod reach;
pub mod sentences;
pub mod shared;

use crate::utf16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Failure(pub &'static str);

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for Failure {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmedRange {
    pub href: String,
    pub start: i32,
    pub end: i32,
}

pub fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

pub(crate) fn length(units: &[u16]) -> i32 {
    i32::try_from(units.len()).unwrap_or(i32::MAX)
}

pub fn at(offset: i32) -> usize {
    usize::try_from(offset).unwrap_or(0)
}

pub fn is_regex_space(unit: u16) -> bool {
    matches!(unit, 0x20 | 0x09..=0x0D)
}

pub(crate) fn visible_runs(units: &[u16]) -> usize {
    units
        .split(|unit| is_regex_space(*unit))
        .filter(|run| !run.is_empty())
        .count()
}

pub fn unit_is_whitespace(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(utf16::is_whitespace)
}

pub fn is_blank(units: &[u16]) -> bool {
    units.iter().all(|unit| unit_is_whitespace(*unit))
}
