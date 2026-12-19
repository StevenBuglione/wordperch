use wordperch_core::numeric::Wrap;

use super::reader::Reader;
use super::{MAX_SFNT, Refusal};

type Read<T> = Result<T, Refusal>;

#[derive(Debug)]
pub(crate) struct Rebuilt {
    pub(crate) glyf: Vec<u8>,
    pub(crate) loca: Vec<u8>,
    pub(crate) x_mins: Vec<i32>,
    pub(crate) forced_long: bool,
}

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
    map.get(i >> 3).is_some_and(|byte| (byte >> (7 - (i & 7))) & 1 == 1)
}

fn put16(out: &mut Vec<u8>, value: i32) {
    out.extend(Wrap::<u16>::wrap(value).to_be_bytes());
}

fn size(n: u64) -> Read<usize> {
    usize::try_from(n).map_err(|_| Refusal::Unreadable)
}

fn length(n: i32) -> Read<usize> {
    usize::try_from(n).map_err(|_| Refusal::Unreadable)
}

pub(crate) fn rebuild(data: &[u8]) -> Read<Rebuilt> {
    let mut h = Reader::new(data);
    h.skip(2)?;
    let options = h.u16()?;
    let count = length(h.u16()?)?;
    let index_format = h.u16()?;
    let mut sizes = [0u64; 7];
    for size in &mut sizes {
        *size = h.u32()?;
    }
    let limit = u64::try_from(data.len()).map_err(|_| Refusal::Unreadable)?;
    if sizes.iter().any(|&s| s > limit) {
        return Err(Refusal::Unreadable);
    }
    let [contours, points, flags, glyphs, composite, boxes, instructions] = sizes;
    let contours = h.sub(size(contours)?)?;
    let points = h.sub(size(points)?)?;
    let flags = h.sub(size(flags)?)?;
    let glyphs = h.sub(size(glyphs)?)?;
    let composite = h.sub(size(composite)?)?;
    let mut boxes = h.sub(size(boxes)?)?;
    let box_bitmap = boxes.bytes(4 * count.div_ceil(32))?;
    let instructions = h.sub(size(instructions)?)?;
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
        if u64::try_from(out.len()).map_err(|_| Refusal::TooLarge)? > MAX_SFNT {
            return Err(Refusal::TooLarge);
        }
    }
    offsets.push(out.len());
    let long = index_format != 0 || out.len() / 2 > 0xFFFF;
    let mut loca = Vec::with_capacity(offsets.len() * if long { 4 } else { 2 });
    for o in offsets {
        if long {
            loca.extend(Wrap::<u32>::wrap(o).to_be_bytes());
        } else {
            loca.extend(Wrap::<u16>::wrap(o / 2).to_be_bytes());
        }
    }
    Ok(Rebuilt {
        glyf: out,
        loca,
        x_mins,
        forced_long: long && index_format == 0,
    })
}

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
            let [first, ..] = bbox;
            *x_min = first;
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
                let instruction_length = s.glyphs.u255()?;
                put16(out, instruction_length);
                out.extend(s.instructions.bytes(length(instruction_length)?)?);
            }
            Ok(())
        }
        _ => Err(Refusal::Unreadable),
    }
}

fn simple(
    s: &mut Streams<'_>,
    index: usize,
    contours: i32,
    has_box: bool,
    x_min: &mut i32,
    out: &mut Vec<u8>,
) -> Read<()> {
    let mut ends = Vec::with_capacity(length(contours)?);
    let mut total = 0i32;
    for _ in 0..contours {
        total += s.points.u255()?;
        ends.push(total - 1);
    }
    if total > 65535 {
        return Err(Refusal::Unreadable);
    }
    let total = length(total)?;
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
    let code = s.instructions.bytes(length(instruction_length)?)?;
    let bbox = if has_box {
        [s.boxes.s16()?, s.boxes.s16()?, s.boxes.s16()?, s.boxes.s16()?]
    } else if total == 0 {
        [0; 4]
    } else {
        let (min, max) = (|v: &[i32]| v.iter().copied().min(), |v: &[i32]| v.iter().copied().max());
        [min(&xs), min(&ys), max(&xs), max(&ys)].map(|v| v.unwrap_or(0))
    };
    let [first, ..] = bbox;
    *x_min = first;
    put16(out, contours);
    for &v in bbox.iter().chain(&ends) {
        put16(out, v);
    }
    put16(out, instruction_length);
    out.extend(code);
    let overlap_first = s.overlap.is_some_and(|map| bit(map, index));
    write_points(out, &on, &xs, &ys, overlap_first);
    Ok(())
}

const fn sign(flag: i32, value: i32) -> i32 {
    if flag & 1 != 0 { value } else { -value }
}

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

fn delta(d: i32, same: i32, short: i32, bytes: &mut Vec<u8>) -> i32 {
    if d == 0 {
        same
    } else if (-255..=255).contains(&d) {
        bytes.push(Wrap::<u8>::wrap(d.unsigned_abs()));
        short | if d > 0 { same } else { 0 }
    } else {
        let [_, _, high, low] = d.to_be_bytes();
        bytes.extend([high, low]);
        0
    }
}

fn write_points(out: &mut Vec<u8>, on: &[bool], xs: &[i32], ys: &[i32], overlap_first: bool) {
    let (mut flags, mut xb, mut yb) = (Vec::with_capacity(on.len()), Vec::new(), Vec::new());
    let (mut px, mut py) = (0i32, 0i32);
    for (p, ((&on_curve, &x), &y)) in on.iter().zip(xs).zip(ys).enumerate() {
        let mut f = i32::from(on_curve);
        if p == 0 && overlap_first {
            f |= 0x40;
        }
        let (dx, dy) = (x.wrapping_sub(px), y.wrapping_sub(py));
        (px, py) = (x, y);
        f |= delta(dx, 0x10, 0x02, &mut xb);
        f |= delta(dy, 0x20, 0x04, &mut yb);
        flags.push(f);
    }
    let mut rest = flags.as_slice();
    while let Some((&flag, tail)) = rest.split_first() {
        let repeat = tail.iter().take(255).take_while(|&&next| next == flag).count();
        if repeat > 0 {
            out.extend([Wrap::<u8>::wrap(flag | 0x08), Wrap::<u8>::wrap(repeat)]);
        } else {
            out.push(Wrap::<u8>::wrap(flag));
        }
        rest = tail.get(repeat..).unwrap_or_default();
    }
    out.extend(xb);
    out.extend(yb);
}
