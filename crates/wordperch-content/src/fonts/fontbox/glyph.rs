//! `FontBox`'s `GlyphTable.getGlyph(0)`: glyph 0's own record must read. A composite's parts are read too, but
//! `FontBox` catches their errors, so they can't refuse a font and aren't read here.

use super::stream::{Fail, Read, Stream};

pub(crate) fn zero(glyf: &[u8], loca: &[u64], glyphs: u32) -> Read<()> {
    if glyphs == 0 {
        return Ok(());
    }
    let (start, end) = (loca[0], loca[1]);
    if start == end || start == glyf.len() as u64 {
        return Ok(());
    }
    let mut s = Stream::new(glyf);
    s.seek(i64::try_from(start).map_err(|_| Fail)?)?;
    let contours = s.s16()?;
    for _ in 0..4 {
        s.s16()?;
    }
    if contours >= 0 {
        simple(&mut s, contours.unsigned_abs() as usize)
    } else {
        composite(&mut s)
    }
}

/// `GlyfSimpleDescript`: end points, instructions (unchecked), flags with their repeats, then coordinates.
fn simple(s: &mut Stream<'_>, contours: usize) -> Read<()> {
    if contours == 0 {
        return Ok(());
    }
    let last = *s.u16s(contours)?.last().ok_or(Fail)?;
    if contours == 1 && last == 65535 {
        return Ok(());
    }
    let points = last as usize + 1;
    let instructions = s.u16()?;
    s.skip_unchecked(instructions as usize);
    let mut flags = vec![0u32; points];
    let mut index = 0;
    while index < points {
        flags[index] = s.u8()?;
        if flags[index] & 8 != 0 {
            let repeats = s.u8()? as usize;
            for i in 1..=repeats {
                if index + i >= points {
                    return Err(Fail);
                }
                flags[index + i] = flags[index];
            }
            index += repeats;
        }
        index += 1;
    }
    for (same, short) in [(0x10, 2), (0x20, 4)] {
        for &flag in &flags {
            match (flag & same != 0, flag & short != 0) {
                (true, false) => {}
                (_, true) => {
                    s.u8()?;
                }
                (false, false) => {
                    s.s16()?;
                }
            }
        }
    }
    Ok(())
}

/// `GlyfCompositeDescript`: the components (byte arguments aren't checked), then the last one's instructions.
fn composite(s: &mut Stream<'_>) -> Read<()> {
    loop {
        let flags = s.s16()?;
        s.u16()?;
        if flags & 1 != 0 {
            s.s16()?;
            s.s16()?;
        } else {
            s.s8();
            s.s8();
        }
        let scales = if flags & 8 != 0 {
            1
        } else if flags & 0x40 != 0 {
            2
        } else if flags & 0x80 != 0 {
            4
        } else {
            0
        };
        for _ in 0..scales {
            s.s16()?;
        }
        if flags & 0x20 == 0 {
            if flags & 0x100 != 0 {
                let length = s.u16()?;
                s.skip_unchecked(length as usize);
            }
            return Ok(());
        }
    }
}
