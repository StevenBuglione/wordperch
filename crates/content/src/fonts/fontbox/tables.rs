use super::stream::{Fail, Read, Stream, size};

pub(crate) fn head(s: &mut Stream<'_>) -> Read<i16> {
    s.fixed()?;
    s.fixed()?;
    s.u32()?;
    s.u32()?;
    s.u16()?;
    s.u16()?;
    s.skip_long();
    s.skip_long();
    for _ in 0..4 {
        s.s16()?;
    }
    s.u16()?;
    s.u16()?;
    s.s16()?;
    let index_to_loc_format = s.s16()?;
    s.s16()?;
    Ok(index_to_loc_format)
}

pub(crate) fn metrics_header(s: &mut Stream<'_>) -> Read<u32> {
    s.fixed()?;
    for _ in 0..3 {
        s.s16()?;
    }
    s.u16()?;
    for _ in 0..11 {
        s.s16()?;
    }
    s.u16()
}

pub(crate) fn maxp(s: &mut Stream<'_>) -> Read<u32> {
    let version = s.fixed()?;
    let glyphs = s.u16()?;
    if version >= 1.0 {
        for _ in 0..13 {
            s.u16()?;
        }
    }
    Ok(glyphs)
}

pub(crate) fn metrics(s: &mut Stream<'_>, long: Option<u32>, glyphs: u32, length: u64) -> Read<()> {
    let long = long.ok_or(Fail)?;
    let mut read = 0u64;
    for _ in 0..long {
        s.u16()?;
        s.s16()?;
        read += 4;
    }
    let mut rest = i64::from(glyphs) - i64::from(long);
    if rest < 0 {
        rest = i64::from(glyphs);
    }
    if read < length {
        for _ in 0..rest {
            if read >= length {
                continue;
            }
            s.s16()?;
            read += 2;
        }
    }
    Ok(())
}

pub(crate) fn loca(s: &mut Stream<'_>, format: Option<i16>, glyphs: u32) -> Read<Vec<u64>> {
    let format = format.ok_or(Fail)?;
    let mut offsets = Vec::with_capacity(size(glyphs)? + 1);
    for _ in 0..=glyphs {
        offsets.push(match format {
            0 => u64::from(s.u16()?) * 2,
            1 => u64::from(s.u32()?),
            _ => return Err(Fail),
        });
    }
    if glyphs == 1 && offsets == [0, 0] {
        return Err(Fail);
    }
    Ok(offsets)
}

pub(crate) fn post(s: &mut Stream<'_>, glyphs: u32) -> Read<()> {
    let format = s.fixed()?;
    s.fixed()?;
    s.s16()?;
    s.s16()?;
    for _ in 0..5 {
        s.u32()?;
    }
    if s.position() == s.len() {
        return Ok(());
    }
    if format.to_bits() == 2.0f32.to_bits() {
        let count = s.u16()?;
        let mut max = i32::MIN;
        for _ in 0..count {
            let index = i32::try_from(s.u16()?).map_err(|_| Fail)?;
            if index <= i32::from(i16::MAX) {
                max = max.max(index);
            }
        }
        if max >= 258 {
            skip_names(s, max - 258)?;
        }
    } else if format.to_bits() == 2.5f32.to_bits() {
        for _ in 0..glyphs {
            s.s8();
        }
    }
    Ok(())
}

fn skip_names(s: &mut Stream<'_>, last: i32) -> Read<()> {
    for _ in 0..=last {
        let length = s.u8()?;
        if s.bytes(i64::from(length)).is_err() {
            break;
        }
    }
    Ok(())
}

pub(crate) fn os2(s: &mut Stream<'_>) -> Read<()> {
    let version = s.u16()?;
    s.s16()?;
    s.u16()?;
    s.u16()?;
    for _ in 0..12 {
        s.s16()?;
    }
    s.bytes(10)?;
    for _ in 0..4 {
        s.u32()?;
    }
    s.bytes(4)?;
    for _ in 0..3 {
        s.u16()?;
    }
    let typo = (0..5).try_for_each(|_| s.u16().map(drop));
    if typo.is_err() {
        return Ok(());
    }
    if version >= 1 && (0..2).try_for_each(|_| s.u32().map(drop)).is_err() {
        return Ok(());
    }
    if version >= 2 {
        let _ = (0..5).try_for_each(|_| s.u16().map(drop));
    }
    Ok(())
}

pub(crate) fn kern(s: &mut Stream<'_>) -> Read<()> {
    let mut version = s.u16()?;
    if version != 0 {
        version = (version << 16) | s.u16()?;
    }
    if version != 0 {
        return Ok(());
    }
    for _ in 0..s.u16()? {
        if s.u16()? != 0 {
            continue;
        }
        if s.u16()? < 6 {
            continue;
        }
        let coverage = s.u16()?;
        if (coverage & 0xFF00) >> 8 == 0 {
            let pairs = s.u16()?;
            s.u16s(3)?;
            for _ in 0..pairs {
                s.u16()?;
                s.u16()?;
                s.s16()?;
            }
        }
    }
    Ok(())
}

pub(crate) fn vorg(s: &mut Stream<'_>) -> Read<()> {
    s.fixed()?;
    s.s16()?;
    for _ in 0..s.u16()? {
        s.u16()?;
        s.s16()?;
    }
    Ok(())
}
