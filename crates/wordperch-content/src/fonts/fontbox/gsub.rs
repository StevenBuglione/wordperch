//! `FontBox`'s `GlyphSubstitutionTable.read`: the script, feature and lookup lists with the subtables `FontBox`
//! understands. What `FontBox` only logs is skipped the same way; what it throws on (the end of the file, a
//! substitution format it requires, a coverage that doesn't match its count, a long ligature) refuses the font.
//! Extracting the substitution data afterwards can't throw, so it isn't ported.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "the format's integer arithmetic: its narrowing casts wrap and truncate exactly as `as` does"
)]

use std::collections::HashSet;

use super::stream::{Fail, Read, Stream};

pub(crate) fn read(s: &mut Stream<'_>) -> Read<()> {
    let start = s.position() as i64;
    s.u16()?;
    let minor = s.u16()?;
    let scripts = s.u16()?;
    let features = s.u16()?;
    let lookups = s.u16()?;
    if minor == 1 {
        s.u32()?;
    }
    script_list(s, start + i64::from(scripts))?;
    feature_list(s, start + i64::from(features))?;
    if lookups > 0 {
        lookup_list(s, start + i64::from(lookups))?;
    }
    Ok(())
}

fn tag(s: &mut Stream<'_>) -> Read<[u8; 4]> {
    let b = s.bytes(4)?;
    Ok([b[0], b[1], b[2], b[3]])
}

fn script_list(s: &mut Stream<'_>, offset: i64) -> Read<()> {
    s.seek(offset)?;
    let count = s.u16()?;
    let mut records = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let tag = tag(s)?;
        let at = s.u16()?;
        if i64::from(at) < s.position() as i64 - offset {
            return Ok(());
        }
        records.push((tag, at));
    }
    let mut seen = HashSet::new();
    for (tag, at) in records {
        if seen.insert(tag) {
            script(s, offset + i64::from(at))?;
        }
    }
    Ok(())
}

fn script(s: &mut Stream<'_>, offset: i64) -> Read<()> {
    s.seek(offset)?;
    let default = s.u16()?;
    let count = s.u16()?;
    let mut records = Vec::with_capacity(count as usize);
    let mut previous: Option<[u8; 4]> = None;
    for _ in 0..count {
        let tag = tag(s)?;
        let at = s.u16()?;
        // An implausible offset or tags out of order leave the script empty, without reading on.
        if i64::from(at) < s.position() as i64 - offset || previous.is_some_and(|p| tag < p) {
            return Ok(());
        }
        previous = Some(tag);
        records.push(at);
    }
    if default != 0 {
        lang_sys(s, offset + i64::from(default))?;
    }
    for at in records {
        lang_sys(s, offset + i64::from(at))?;
    }
    Ok(())
}

fn lang_sys(s: &mut Stream<'_>, offset: i64) -> Read<()> {
    s.seek(offset)?;
    s.u16()?;
    s.u16()?;
    let count = s.u16()?;
    s.u16s(count as usize)?;
    Ok(())
}

/// Java's `\w{4}`: four ASCII letters, digits or underscores.
fn word(tag: [u8; 4]) -> bool {
    tag.iter().all(|&b| b.is_ascii_alphanumeric() || b == b'_')
}

fn feature_list(s: &mut Stream<'_>, offset: i64) -> Read<()> {
    s.seek(offset)?;
    let count = s.u16()?;
    let mut records = Vec::with_capacity(count as usize);
    let mut previous: Option<[u8; 4]> = None;
    for _ in 0..count {
        let tag = tag(s)?;
        // Out of order: tolerated between two word-like tags, otherwise the list is dropped unread.
        if let Some(p) = previous
            && tag < p
            && !(word(tag) && word(p))
        {
            return Ok(());
        }
        previous = Some(tag);
        records.push(s.u16()?);
    }
    for at in records {
        s.seek(offset + i64::from(at))?;
        s.u16()?;
        let lookups = s.u16()?;
        s.u16s(lookups as usize)?;
    }
    Ok(())
}

fn lookup_list(s: &mut Stream<'_>, offset: i64) -> Read<()> {
    s.seek(offset)?;
    let count = s.u16()?;
    let offsets = s.u16s(count as usize)?;
    let mut read = HashSet::new();
    for at in offsets {
        if read.insert(at) {
            lookup(s, offset + i64::from(at))?;
        }
    }
    Ok(())
}

fn lookup(s: &mut Stream<'_>, offset: i64) -> Read<()> {
    s.seek(offset)?;
    let mut kind = s.u16()?;
    let flag = s.u16()?;
    let count = s.u16()?;
    let mut subtables = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let at = s.u16()?;
        if at == 0 || offset + i64::from(at) > s.len() as i64 {
            return Ok(());
        }
        subtables.push(offset + i64::from(at));
    }
    if flag & 0x10 != 0 {
        s.u16()?;
    }
    match kind {
        1..=4 => {
            for at in subtables {
                subtable(s, at, kind)?;
            }
        }
        7 => {
            for at in subtables {
                s.seek(at)?;
                if s.u16()? != 1 {
                    continue;
                }
                let extension = s.u16()?;
                if kind != 7 && kind != extension {
                    continue;
                }
                kind = extension;
                let target = at + i64::from(s.u32()?);
                subtable(s, target, extension)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn subtable(s: &mut Stream<'_>, offset: i64, kind: u32) -> Read<()> {
    match kind {
        1 => single(s, offset),
        2 | 3 => sequences(s, offset),
        4 => ligatures(s, offset),
        _ => Ok(()),
    }
}

fn single(s: &mut Stream<'_>, offset: i64) -> Read<()> {
    s.seek(offset)?;
    match s.u16()? {
        1 => {
            let coverage = s.u16()?;
            s.s16()?;
            coverage_table(s, offset + i64::from(coverage)).map(drop)
        }
        2 => {
            let coverage = s.u16()?;
            let count = s.u16()?;
            s.u16s(count as usize)?;
            coverage_table(s, offset + i64::from(coverage)).map(drop)
        }
        _ => Ok(()),
    }
}

/// Multiple (2) and alternate (3) substitution share their layout: sets of glyph lists, one per covered glyph.
fn sequences(s: &mut Stream<'_>, offset: i64) -> Read<()> {
    s.seek(offset)?;
    if s.u16()? != 1 {
        return Err(Fail);
    }
    let coverage = s.u16()?;
    let count = s.u16()?;
    let sets = s.u16s(count as usize)?;
    if coverage_table(s, offset + i64::from(coverage))? != u64::from(count) {
        return Err(Fail);
    }
    for at in sets {
        s.seek(offset + i64::from(at))?;
        let glyphs = s.u16()?;
        s.u16s(glyphs as usize)?;
    }
    Ok(())
}

fn ligatures(s: &mut Stream<'_>, offset: i64) -> Read<()> {
    s.seek(offset)?;
    if s.u16()? != 1 {
        return Err(Fail);
    }
    let coverage = s.u16()?;
    let count = s.u16()?;
    let sets = s.u16s(count as usize)?;
    if coverage_table(s, offset + i64::from(coverage))? != u64::from(count) {
        return Err(Fail);
    }
    for at in sets {
        let set = offset + i64::from(at);
        s.seek(set)?;
        let ligatures = s.u16()?;
        for ligature in s.u16s(ligatures as usize)? {
            s.seek(set + i64::from(ligature))?;
            s.u16()?;
            let components = s.u16()?;
            if components > 100 {
                return Err(Fail);
            }
            s.u16s(components.saturating_sub(1) as usize)?;
        }
    }
    Ok(())
}

/// How many glyphs a coverage table lists: a list, or ranges (each from its first to its last glyph, none when
/// they're reversed). Only the count is ever compared.
fn coverage_table(s: &mut Stream<'_>, offset: i64) -> Read<u64> {
    s.seek(offset)?;
    match s.u16()? {
        1 => {
            let count = s.u16()?;
            Ok(s.u16s(count as usize)?.len() as u64)
        }
        2 => {
            let mut glyphs = 0;
            for _ in 0..s.u16()? {
                let (first, last) = (s.u16()?, s.u16()?);
                s.u16()?;
                glyphs += u64::from((last + 1).saturating_sub(first));
            }
            Ok(glyphs)
        }
        _ => Err(Fail),
    }
}
