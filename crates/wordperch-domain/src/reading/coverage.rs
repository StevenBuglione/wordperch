//! Confirmed reading in one section (`shared/core` `Coverage.kt`): ranges merge, and only a range from the very start
//! is a confirmed prefix. A seek is never a range. Pinned by `tests/fixtures/reading.json` `coverage.vectors`.

use super::anchor::valid_offsets;

/// A half-open range of UTF-16 offsets in one section (`ReadRange`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadRange {
    pub start: i32,
    pub end: i32,
}

/// `mergeReadRanges`: the ranges sorted and joined where they touch or overlap; `None` when any is empty or has an end
/// that is not a valid boundary in `text`.
pub fn merge_read_ranges(text: &[u16], ranges: &[ReadRange]) -> Option<Vec<ReadRange>> {
    if ranges
        .iter()
        .any(|r| r.start == r.end || !valid_offsets(text, r.start, r.end))
    {
        return None;
    }
    let mut sorted = ranges.to_vec();
    sorted.sort_by_key(|r| r.start);
    let mut merged: Vec<ReadRange> = Vec::with_capacity(sorted.len());
    for range in sorted {
        match merged.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => merged.push(range),
        }
    }
    Some(merged)
}

/// `confirmedPrefixEnd`: where the confirmed prefix of `text` ends, from flat pairs of offsets; 0 when nothing from the
/// start is read and -1 when the input is not valid.
pub fn confirmed_prefix_end(text: &[u16], offsets: &[i32]) -> i32 {
    if !offsets.len().is_multiple_of(2) {
        return -1;
    }
    let ranges: Vec<ReadRange> = offsets
        .as_chunks::<2>()
        .0
        .iter()
        .map(|[start, end]| ReadRange {
            start: *start,
            end: *end,
        })
        .collect();
    match merge_read_ranges(text, &ranges) {
        None => -1,
        Some(merged) => merged.first().filter(|r| r.start == 0).map_or(0, |r| r.end),
    }
}
