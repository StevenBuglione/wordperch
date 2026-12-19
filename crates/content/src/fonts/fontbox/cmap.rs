use std::collections::HashMap;

use wordperch_core::numeric::Wrap;

use super::stream::{Fail, Read, Stream, size};

#[derive(Debug)]
pub(crate) struct Subtable<'a> {
    pub(crate) platform: u32,
    pub(crate) encoding: u32,
    map: Map<'a>,
}

#[derive(Debug)]
enum Map<'a> {
    Table(HashMap<i32, i32>),
    HighByte(&'a [u8], Vec<(i32, u32, i32, usize)>, u32),
    Segments(&'a [u8], Vec<(i32, i32, i32, u32, usize)>),
    Ranges(Vec<(i64, i64, i64, bool)>),
}

impl Subtable<'_> {
    pub(crate) fn glyph(&self, code: i32) -> i32 {
        match &self.map {
            Map::Table(map) => map.get(&code).copied().unwrap_or(0),
            Map::HighByte(font, headers, glyphs) => high_byte(font, headers, *glyphs, code),
            Map::Segments(font, segments) => segment(font, segments, code),
            Map::Ranges(ranges) => range_glyph(ranges, i64::from(code)),
        }
    }
}

fn range_glyph(ranges: &[(i64, i64, i64, bool)], code: i64) -> i32 {
    ranges
        .iter()
        .rev()
        .find(|r| (r.0..=r.1).contains(&code))
        .map_or(0, |&(first, _, glyph, constant)| {
            Wrap::<i32>::wrap(if constant { glyph } else { glyph + code - first })
        })
}

fn u16_at(font: &[u8], at: usize) -> i32 {
    font.get(at..)
        .and_then(<[u8]>::first_chunk::<2>)
        .map_or(0, |&[high, low]| (i32::from(high) << 8) | i32::from(low))
}

pub(crate) fn read<'a>(s: &mut Stream<'a>, table_offset: u64, glyphs: u32) -> Read<Vec<Subtable<'a>>> {
    s.u16()?;
    let count = s.u16()?;
    let mut headers = Vec::with_capacity(size(count)?);
    for _ in 0..count {
        headers.push((s.u16()?, s.u16()?, s.u32()?));
    }
    let mut subtables = Vec::with_capacity(headers.len());
    for (platform, encoding, offset) in headers {
        s.seek((table_offset + u64::from(offset)).cast_signed())?;
        let map = subtable_body(s, glyphs)?;
        subtables.push(Subtable {
            platform,
            encoding,
            map,
        });
    }
    Ok(subtables)
}

fn subtable_body<'a>(s: &mut Stream<'a>, glyphs: u32) -> Read<Map<'a>> {
    let format = s.u16()?;
    if format < 8 {
        s.u16()?;
        s.u16()?;
    } else {
        s.u16()?;
        s.u32()?;
        s.u32()?;
    }
    match format {
        0 => Ok(Map::Table(
            (0i32..)
                .zip(s.bytes(256)?)
                .map(|(code, &glyph)| (code, i32::from(glyph)))
                .collect(),
        )),
        2 => format2(s, glyphs),
        4 => format4(s),
        6 => {
            let first = s.u16()?.cast_signed();
            let count = s.u16()?;
            let glyphs = s.u16s(size(count)?)?;
            Ok(Map::Table(
                (first..).zip(glyphs).map(|(code, g)| (code, g.cast_signed())).collect(),
            ))
        }
        8 => format8(s, glyphs),
        10 => format10(s).map(|()| Map::Table(HashMap::new())),
        12 => format12(s, glyphs),
        13 => format13(s, glyphs),
        14 => Ok(Map::Table(HashMap::new())),
        _ => Err(Fail),
    }
}

fn format2<'a>(s: &mut Stream<'a>, glyphs: u32) -> Read<Map<'a>> {
    let mut max = 0;
    for _ in 0..256 {
        max = max.max(s.u16()? / 8);
    }
    let mut headers = Vec::with_capacity(size(max)? + 1);
    for i in 0..=max {
        let first = s.u16()?.cast_signed();
        let count = s.u16()?;
        let delta = i32::from(s.s16()?);
        let range = s.u16()?.cast_signed() - (max.cast_signed() + 1 - i.cast_signed() - 1) * 8 - 2;
        headers.push((first, count, delta, range));
    }
    let start = i64::try_from(s.position()).map_err(|_| Fail)?;
    let font = s.data();
    if glyphs == 0 {
        return Ok(Map::Table(HashMap::new()));
    }
    let mut placed = Vec::with_capacity(headers.len());
    for (first, count, delta, range) in headers {
        s.seek(start + i64::from(range))?;
        if count > 0 && s.position() + 2 * size(count)? > s.len() {
            return Err(Fail);
        }
        placed.push((first, count, delta, s.position()));
    }
    Ok(Map::HighByte(font, placed, glyphs))
}

fn high_byte(font: &[u8], headers: &[(i32, u32, i32, usize)], glyphs: u32, code: i32) -> i32 {
    for (i, &(first, count, delta, at)) in headers.iter().enumerate().rev() {
        let j = code - (Wrap::<i32>::wrap(i) << 8) - first;
        let Ok(offset) = usize::try_from(j) else {
            continue;
        };
        if j >= count.cast_signed() {
            continue;
        }
        let mut p = u16_at(font, at + 2 * offset);
        if p > 0 {
            p = (p + delta) % 65536;
            if p < 0 {
                p += 65536;
            }
        }
        if p < glyphs.cast_signed() {
            return p;
        }
    }
    0
}

fn format4<'a>(s: &mut Stream<'a>) -> Read<Map<'a>> {
    let count = size(s.u16()? / 2)?;
    s.u16s(3)?;
    let ends = s.u16s(count)?;
    s.u16()?;
    let starts = s.u16s(count)?;
    let deltas = s.u16s(count)?;
    let range_at = s.position();
    let ranges = s.u16s(count)?;
    let mut segments = Vec::with_capacity(count);
    let columns = starts.iter().zip(&ends).zip(&deltas).zip(&ranges);
    for (i, (((&start, &end), &delta), &range)) in columns.enumerate() {
        let (start, end) = (start.cast_signed(), end.cast_signed());
        if start == 65535 || end == 65535 {
            continue;
        }
        let at = range_at + i * 2 + size(range)?;
        if range != 0 && start <= end && usize::try_from(end - start).is_ok_and(|span| at + span * 2 + 2 > s.len()) {
            return Err(Fail);
        }
        segments.push((start, end, delta.cast_signed(), range, at));
    }
    Ok(Map::Segments(s.data(), segments))
}

fn segment(font: &[u8], segments: &[(i32, i32, i32, u32, usize)], code: i32) -> i32 {
    for &(start, end, delta, range, at) in segments.iter().rev() {
        if !(start..=end).contains(&code) {
            continue;
        }
        if range == 0 {
            return (code + delta) & 0xFFFF;
        }
        let glyph = usize::try_from(code - start).map_or(0, |offset| u16_at(font, at + offset * 2));
        if glyph != 0 {
            return (glyph + delta) & 0xFFFF;
        }
    }
    0
}

fn format8<'a>(s: &mut Stream<'a>, glyphs: u32) -> Read<Map<'a>> {
    s.skip_unchecked(8192);
    let groups = s.u32()?;
    if groups > 65536 {
        return Err(Fail);
    }
    let mut ranges = Vec::new();
    if glyphs == 0 {
        return Ok(Map::Ranges(ranges));
    }
    for _ in 0..groups {
        let (first, end, start_glyph) = (i64::from(s.u32()?), i64::from(s.u32()?), i64::from(s.u32()?));
        if first > end || end >= 65536 || start_glyph + (end - first) >= i64::from(glyphs) {
            return Err(Fail);
        }
        ranges.push((first, end, start_glyph, false));
    }
    Ok(Map::Ranges(ranges))
}

fn format10(s: &mut Stream<'_>) -> Read<()> {
    let start = i64::from(s.u32()?);
    let count = i64::from(s.u32()?);
    if count > i64::from(i32::MAX) {
        return Err(Fail);
    }
    let end = start + count;
    if start > 0x10_FFFF || end > 0x10_FFFF || (0xD800..=0xDFFF).contains(&end) {
        return Err(Fail);
    }
    Ok(())
}

fn valid_codes(first: i64, end: i64) -> bool {
    let bad = |c: i64| c > 0x10_FFFF || (0xD800..=0xDFFF).contains(&c);
    !(bad(first) || bad(end) || (end > 0 && end < first))
}

fn format12<'a>(s: &mut Stream<'a>, glyphs: u32) -> Read<Map<'a>> {
    let groups = s.u32()?;
    let mut ranges = Vec::new();
    if glyphs == 0 {
        return Ok(Map::Ranges(ranges));
    }
    for _ in 0..groups {
        let (first, end, start_glyph) = (i64::from(s.u32()?), i64::from(s.u32()?), i64::from(s.u32()?));
        if !valid_codes(first, end) {
            return Err(Fail);
        }
        let last = (end - first).min(i64::from(glyphs) - 1 - start_glyph);
        if last >= 0 {
            ranges.push((first, first + last, start_glyph, false));
        }
    }
    Ok(Map::Ranges(ranges))
}

fn format13<'a>(s: &mut Stream<'a>, glyphs: u32) -> Read<Map<'a>> {
    let groups = s.u32()?;
    let mut ranges = Vec::new();
    if glyphs == 0 {
        return Ok(Map::Ranges(ranges));
    }
    for _ in 0..groups {
        let (first, end, glyph) = (i64::from(s.u32()?), i64::from(s.u32()?), i64::from(s.u32()?));
        if glyph > i64::from(glyphs) {
            break;
        }
        if !valid_codes(first, end) {
            return Err(Fail);
        }
        if end >= first {
            if glyph == i64::from(glyphs) {
                return Err(Fail);
            }
            ranges.push((first, end, glyph, true));
        }
    }
    Ok(Map::Ranges(ranges))
}
