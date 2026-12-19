use super::stream::{Fail, Read, Stream, size};

pub(crate) fn zero(glyf: &[u8], loca: &[u64], glyphs: u32) -> Read<()> {
    if glyphs == 0 {
        return Ok(());
    }
    let &[start, end, ..] = loca else {
        return Err(Fail);
    };
    if start == end || start == u64::try_from(glyf.len()).map_err(|_| Fail)? {
        return Ok(());
    }
    let mut s = Stream::new(glyf);
    s.seek(i64::try_from(start).map_err(|_| Fail)?)?;
    let contours = s.s16()?;
    for _ in 0..4 {
        s.s16()?;
    }
    if contours >= 0 {
        simple(&mut s, usize::from(contours.unsigned_abs()))
    } else {
        composite(&mut s)
    }
}

fn simple(s: &mut Stream<'_>, contours: usize) -> Read<()> {
    if contours == 0 {
        return Ok(());
    }
    let last = *s.u16s(contours)?.last().ok_or(Fail)?;
    if contours == 1 && last == 65535 {
        return Ok(());
    }
    let points = size(last)? + 1;
    let instructions = s.u16()?;
    s.skip_unchecked(size(instructions)?);
    let mut flags = vec![0u32; points];
    let mut index = 0;
    while index < points {
        let flag = s.u8()?;
        let repeats = if flag & 8 != 0 { size(s.u8()?)? } else { 0 };
        flags.get_mut(index..=index + repeats).ok_or(Fail)?.fill(flag);
        index += repeats + 1;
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
                s.skip_unchecked(size(length)?);
            }
            return Ok(());
        }
    }
}
