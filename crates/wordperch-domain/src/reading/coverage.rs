use super::anchor::valid_offsets;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadRange {
    pub start: i32,
    pub end: i32,
}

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
