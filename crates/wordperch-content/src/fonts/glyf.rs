//! WOFF2's transformed `glyf` table, rebuilt into plain `glyf` and `loca` with a fixed
//! layout, including how it writes each glyph's points (so the bytes, and so the font's hash, are the same).

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "the format's integer arithmetic: its narrowing casts wrap and truncate exactly as `as` does"
)]

use super::reader::Reader;
use super::{MAX_SFNT, Refusal};

type Read<T> = Result<T, Refusal>;

/// The rebuilt tables, each glyph's left edge (for a transformed `hmtx`), and whether `loca` had to be made long
/// though the font asked for short offsets.
#[derive(Debug)]
pub(crate) struct Rebuilt {
    pub(crate) glyf: Vec<u8>,
    pub(crate) loca: Vec<u8>,
    pub(crate) x_mins: Vec<i32>,
    pub(crate) forced_long: bool,
}

/// The streams the transformed table is split into.
struct Streams<'a> {
    contours: Reader<'a>,
    points: Reader<'a>,
    flags: Reader<'a>,
    glyphs: Reader<'a>,
    composite: Reader<'a>,
    boxes: Reader<'a>,
    box_bitmap: &'a [u8],
    instructions: Reader<'a>,
    overlap: Option<&'a [u8]>,
}

fn bit(map: &[u8], i: usize) -> bool {
    (map[i >> 3] >> (7 - (i & 7))) & 1 == 1
}

fn put16(out: &mut Vec<u8>, value: i32) {
    out.extend((value as u16).to_be_bytes());
}

pub(crate) fn rebuild(data: &[u8]) -> Read<Rebuilt> {
    let mut h = Reader::new(data);
    h.skip(2)?;
    let options = h.u16()?;
    let count = h.u16()? as usize;
    let index_format = h.u16()?;
    let mut sizes = [0u64; 7];
    for size in &mut sizes {
        *size = h.u32()?;
    }
    if sizes.iter().any(|&s| s > data.len() as u64) {
        return Err(Refusal::Unreadable);
    }
    let contours = h.sub(sizes[0] as usize)?;
    let points = h.sub(sizes[1] as usize)?;
    let flags = h.sub(sizes[2] as usize)?;
    let glyphs = h.sub(sizes[3] as usize)?;
    let composite = h.sub(sizes[4] as usize)?;
    let mut boxes = h.sub(sizes[5] as usize)?;
    let box_bitmap = boxes.bytes(4 * count.div_ceil(32))?;
    let instructions = h.sub(sizes[6] as usize)?;
    let overlap = if options & 1 != 0 {
        Some(h.bytes(count.div_ceil(8))?)
    } else {
        None
    };
    let mut s = Streams {
        contours,
        points,
        flags,
        glyphs,
        composite,
        boxes,
        box_bitmap,
        instructions,
        overlap,
    };
    let mut out = Vec::new();
    let mut offsets = Vec::with_capacity(count + 1);
    let mut x_mins = vec![0; count];
    for (i, x_min) in x_mins.iter_mut().enumerate() {
        offsets.push(out.len());
        glyph(&mut s, i, x_min, &mut out)?;
        out.resize((out.len() + 3) & !3, 0);
        if out.len() as u64 > MAX_SFNT {
            return Err(Refusal::TooLarge);
        }
    }
    offsets.push(out.len());
    let long = index_format != 0 || out.len() / 2 > 0xFFFF;
    let mut loca = Vec::with_capacity(offsets.len() * if long { 4 } else { 2 });
    for o in offsets {
        if long {
            loca.extend((o as u32).to_be_bytes());
        } else {
            loca.extend(((o / 2) as u16).to_be_bytes());
        }
    }
    Ok(Rebuilt {
        glyf: out,
        loca,
        x_mins,
        forced_long: long && index_format == 0,
    })
}

/// One glyph: empty, simple (contours of points) or composite (other glyphs placed).
fn glyph(s: &mut Streams<'_>, i: usize, x_min: &mut i32, out: &mut Vec<u8>) -> Read<()> {
    let n = s.contours.s16()?;
    let has_box = bit(s.box_bitmap, i);
    match n {
        0 if has_box => Err(Refusal::Unreadable),
        0 => Ok(()),
        1.. => simple(s, i, n, has_box, x_min, out),
        -1 if !has_box => Err(Refusal::Unreadable),
        -1 => {
            let bbox = [s.boxes.s16()?, s.boxes.s16()?, s.boxes.s16()?, s.boxes.s16()?];
            *x_min = bbox[0];
            put16(out, -1);
            for &v in &bbox {
                put16(out, v);
            }
            let mut has_instructions = false;
            loop {
                let flags = s.composite.u16()?;
                put16(out, flags);
                put16(out, s.composite.u16()?);
                let arguments = if flags & 1 != 0 { 4 } else { 2 };
                let scale = if flags & 8 != 0 {
                    2
                } else if flags & 0x40 != 0 {
                    4
                } else if flags & 0x80 != 0 {
                    8
                } else {
                    0
                };
                let size = arguments + scale;
                out.extend(s.composite.bytes(size)?);
                has_instructions |= flags & 0x100 != 0;
                if flags & 0x20 == 0 {
                    break;
                }
            }
            if has_instructions {
                let length = s.glyphs.u255()?;
                put16(out, length);
                out.extend(s.instructions.bytes(length as usize)?);
            }
            Ok(())
        }
        _ => Err(Refusal::Unreadable),
    }
}

#[allow(
    clippy::many_single_char_names,
    reason = "the names of the WOFF2 specification's glyph reconstruction"
)]
fn simple(s: &mut Streams<'_>, i: usize, n: i32, has_box: bool, x_min: &mut i32, out: &mut Vec<u8>) -> Read<()> {
    let mut ends = Vec::with_capacity(n as usize);
    let mut total = 0i32;
    for _ in 0..n {
        total += s.points.u255()?;
        ends.push(total - 1);
    }
    if total > 65535 {
        return Err(Refusal::Unreadable);
    }
    let total = total as usize;
    let (mut on, mut xs, mut ys) = (
        Vec::with_capacity(total),
        Vec::with_capacity(total),
        Vec::with_capacity(total),
    );
    let (mut x, mut y) = (0i32, 0i32);
    for _ in 0..total {
        let raw = s.flags.u8()?;
        on.push(raw & 0x80 == 0);
        let (dx, dy) = triplet(raw & 0x7F, &mut s.glyphs)?;
        x = x.wrapping_add(dx);
        y = y.wrapping_add(dy);
        xs.push(x);
        ys.push(y);
    }
    let instruction_length = s.glyphs.u255()?;
    let code = s.instructions.bytes(instruction_length as usize)?;
    let bbox = if has_box {
        [s.boxes.s16()?, s.boxes.s16()?, s.boxes.s16()?, s.boxes.s16()?]
    } else if total == 0 {
        [0; 4]
    } else {
        let (min, max) = (|v: &[i32]| v.iter().copied().min(), |v: &[i32]| v.iter().copied().max());
        [min(&xs), min(&ys), max(&xs), max(&ys)].map(|v| v.unwrap_or(0))
    };
    *x_min = bbox[0];
    put16(out, n);
    for &v in bbox.iter().chain(&ends) {
        put16(out, v);
    }
    put16(out, instruction_length);
    out.extend(code);
    let overlap_first = s.overlap.is_some_and(|map| bit(map, i));
    write_points(out, &on, &xs, &ys, overlap_first);
    Ok(())
}

const fn sign(flag: i32, value: i32) -> i32 {
    if flag & 1 != 0 { value } else { -value }
}

/// A point's move, from its flag and the bytes it says follow.
fn triplet(flag: i32, s: &mut Reader<'_>) -> Read<(i32, i32)> {
    Ok(match flag {
        ..10 => (0, sign(flag, ((flag & 0x0E) << 7) + s.u8()?)),
        10..20 => (sign(flag, (((flag - 10) & 0x0E) << 7) + s.u8()?), 0),
        20..84 => {
            let (b0, b1) = (flag - 20, s.u8()?);
            (
                sign(flag, 1 + (b0 & 0x30) + (b1 >> 4)),
                sign(flag >> 1, 1 + ((b0 & 0x0C) << 2) + (b1 & 0x0F)),
            )
        }
        84..120 => {
            let (b0, a, b) = (flag - 84, s.u8()?, s.u8()?);
            (
                sign(flag, 1 + ((b0 / 12) << 8) + a),
                sign(flag >> 1, 1 + (((b0 % 12) >> 2) << 8) + b),
            )
        }
        120..124 => {
            let (a, b, c) = (s.u8()?, s.u8()?, s.u8()?);
            (sign(flag, (a << 4) + (b >> 4)), sign(flag >> 1, ((b & 0x0F) << 8) + c))
        }
        _ => {
            let (a, b) = (s.u16()?, s.u16()?);
            (sign(flag, a), sign(flag >> 1, b))
        }
    })
}

/// One axis of a point's move as TrueType stores it: nothing, a byte with the sign in the flag, or two bytes.
fn delta(d: i32, same: i32, short: i32, bytes: &mut Vec<u8>) -> i32 {
    if d == 0 {
        same
    } else if (-255..=255).contains(&d) {
        bytes.push(d.unsigned_abs() as u8);
        short | if d > 0 { same } else { 0 }
    } else {
        bytes.extend([(d >> 8) as u8, d as u8]);
        0
    }
}

/// Points as TrueType stores them: a flag per point (runs of the same flag repeated), then x and y deltas.
fn write_points(out: &mut Vec<u8>, on: &[bool], xs: &[i32], ys: &[i32], overlap_first: bool) {
    let (mut flags, mut xb, mut yb) = (Vec::with_capacity(on.len()), Vec::new(), Vec::new());
    let (mut px, mut py) = (0i32, 0i32);
    for p in 0..on.len() {
        let mut f = i32::from(on[p]);
        if p == 0 && overlap_first {
            f |= 0x40;
        }
        let (dx, dy) = (xs[p].wrapping_sub(px), ys[p].wrapping_sub(py));
        (px, py) = (xs[p], ys[p]);
        f |= delta(dx, 0x10, 0x02, &mut xb);
        f |= delta(dy, 0x20, 0x04, &mut yb);
        flags.push(f);
    }
    let mut p = 0;
    while p < flags.len() {
        let mut repeat = 0;
        while p + repeat + 1 < flags.len() && flags[p + repeat + 1] == flags[p] && repeat < 255 {
            repeat += 1;
        }
        if repeat > 0 {
            out.extend([(flags[p] | 0x08) as u8, repeat as u8]);
        } else {
            out.push(flags[p] as u8);
        }
        p += repeat + 1;
    }
    out.extend(xb);
    out.extend(yb);
}
