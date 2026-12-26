use super::super::bytes::{Source, part};
use super::{Clock, TABLE, Track, deep, first, whole};

pub(super) struct Sample {
    pub(super) start_ms: u64,
    pub(super) end_ms: u64,
    pub(super) place: u64,
    pub(super) size: u64,
}

fn row(bytes: &[u8], head: usize, wide: usize, index: usize) -> Option<u64> {
    part(bytes, index.checked_mul(wide)?.checked_add(head)?, wide.min(8))
}

fn spans(times: &[u8], most: usize) -> Option<Vec<(u64, u64)>> {
    let (mut spans, mut now) = (Vec::new(), 0_u64);
    for index in 0..usize::try_from(part(times, 4, 4)?).ok()? {
        let pair = row(times, 8, 8, index)?;
        for _ in 0..pair >> 32 {
            if spans.len() >= most {
                return Some(spans);
            }
            let end = now.checked_add(pair & 0xFFFF_FFFF)?;
            spans.push((now, end));
            now = end;
        }
    }
    Some(spans)
}

fn sizes(bytes: &[u8], count: usize) -> Option<Vec<u64>> {
    let same = part(bytes, 4, 4)?;
    if same > 0 {
        return Some(vec![same; count]);
    }
    (0..count).map(|index| row(bytes, 12, 4, index)).collect()
}

fn places(pieces: &[u8], runs: &[u8], wide: usize, sizes: &[u64]) -> Option<Vec<u64>> {
    let mut places = Vec::new();
    let runs_there = usize::try_from(part(runs, 4, 4)?).ok()?;
    let mut run = 0;
    for piece in 0..usize::try_from(part(pieces, 4, 4)?).ok()? {
        let number = u64::try_from(piece).ok()? + 1;
        while run + 1 < runs_there && part(runs, 8 + (run + 1) * 12, 4)? <= number {
            run += 1;
        }
        let mut place = row(pieces, 8, wide, piece)?;
        for _ in 0..part(runs, 12 + run * 12, 4)? {
            let Some(size) = sizes.get(places.len()) else {
                return Some(places);
            };
            places.push(place);
            place = place.checked_add(*size)?;
        }
    }
    Some(places)
}

pub(super) fn samples(source: &mut Source, track: &Track, most: usize) -> Option<Vec<Sample>> {
    let clock = deep(source, track.space, &[*b"mdia", *b"mdhd"])?;
    let clock = Clock::read(source, clock)?;
    let table = deep(source, track.space, &TABLE)?;
    let mut part_of = |kind| {
        let space = first(source, table, kind)?;
        whole(source, space)
    };
    let spans = spans(&part_of(*b"stts")?, most)?;
    let sizes = sizes(&part_of(*b"stsz")?, spans.len())?;
    let runs = part_of(*b"stsc")?;
    let (pieces, wide) = match part_of(*b"stco") {
        Some(pieces) => (pieces, 4),
        None => (part_of(*b"co64")?, 8),
    };
    let places = places(&pieces, &runs, wide, &sizes)?;
    let all = spans.into_iter().zip(sizes).zip(places);
    all.map(|(((start, end), size), place)| {
        Some(Sample {
            start_ms: clock.ms(start)?,
            end_ms: clock.ms(end)?,
            place,
            size,
        })
    })
    .collect()
}
