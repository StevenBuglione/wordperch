use super::icc;
use super::{Failed, Read};

const SOI: u8 = 0xD8;
const EOI: u8 = 0xD9;
const APP2: u8 = 0xE2;

struct Source<'a> {
    data: &'a [u8],
    at: usize,
    fake: &'static [u8],
}

impl Source<'_> {
    fn byte(&mut self) -> u8 {
        if let Some((&byte, rest)) = self.fake.split_first() {
            self.fake = rest;
            return byte;
        }
        if let Some(&byte) = self.data.get(self.at) {
            self.at += 1;
            return byte;
        }
        self.fake = &[EOI];
        0xFF
    }

    fn two(&mut self) -> i64 {
        (i64::from(self.byte()) << 8) | i64::from(self.byte())
    }

    fn skip(&mut self, n: i64) {
        let n = usize::try_from(n).unwrap_or(0);
        if self.fake.is_empty() {
            self.at = self.at.saturating_add(n);
        } else if n <= self.fake.len() {
            self.fake = self.fake.get(n..).unwrap_or_default();
        } else {
            self.fake = &[];
            self.at = self.data.len();
        }
    }
}

#[derive(Debug)]
enum Header {
    Image { width: i64, height: i64, icc: Vec<Vec<u8>> },
    TablesOnly,
}

#[derive(Debug, Default)]
struct Frame {
    seen: bool,
    lossless: bool,
    precision: i64,
    width: i64,
    height: i64,
    ids: Vec<i64>,
    sampling: Vec<(i64, i64)>,
}

fn sof(src: &mut Source<'_>, frame: &mut Frame, lossless: bool) -> Read<()> {
    if frame.seen {
        return Err(Failed);
    }
    frame.lossless = lossless;
    let length = src.two();
    frame.precision = i64::from(src.byte());
    frame.height = src.two();
    frame.width = src.two();
    let components = i64::from(src.byte());
    if frame.height <= 0 || frame.width <= 0 || components <= 0 || length - 8 != components * 3 {
        return Err(Failed);
    }
    for _ in 0..components {
        frame.ids.push(i64::from(src.byte()));
        let c = i64::from(src.byte());
        frame.sampling.push(((c >> 4) & 15, c & 15));
        src.byte();
    }
    frame.seen = true;
    Ok(())
}

fn sos(src: &mut Source<'_>, frame: &Frame) -> Read<()> {
    if !frame.seen {
        return Err(Failed);
    }
    let length = src.two();
    let n = i64::from(src.byte());
    if length != n * 2 + 6 || !(1..=4).contains(&n) {
        return Err(Failed);
    }
    let mut slots: [Option<usize>; 4] = [None; 4];
    for i in 0..usize::try_from(n).map_err(|_| Failed)? {
        let id = i64::from(src.byte());
        src.byte();
        let found = frame
            .ids
            .iter()
            .take(4)
            .enumerate()
            .find(|(ci, c)| **c == id && slots.get(*ci).is_some_and(Option::is_none));
        let Some((index, _)) = found else {
            return Err(Failed);
        };
        *slots.get_mut(i).ok_or(Failed)? = Some(index);
        if slots.get(..i).is_some_and(|earlier| earlier.contains(&Some(index))) {
            return Err(Failed);
        }
    }
    src.byte();
    src.byte();
    src.byte();
    Ok(())
}

fn dht(src: &mut Source<'_>) -> Read<()> {
    let mut length = src.two() - 2;
    while length > 16 {
        let index = i64::from(src.byte());
        let count: i64 = (0..16).map(|_| i64::from(src.byte())).sum();
        length -= 17;
        if count > 256 || count > length {
            return Err(Failed);
        }
        for _ in 0..count {
            src.byte();
        }
        length -= count;
        if (index & !0x10) >= 4 {
            return Err(Failed);
        }
    }
    if length == 0 { Ok(()) } else { Err(Failed) }
}

fn dqt(src: &mut Source<'_>) -> Read<()> {
    let mut length = src.two() - 2;
    while length > 0 {
        let n = src.byte();
        if n & 0x0F >= 4 {
            return Err(Failed);
        }
        let wide = n >> 4 != 0;
        for _ in 0..64 {
            if wide {
                src.two();
            } else {
                src.byte();
            }
        }
        length -= if wide { 129 } else { 65 };
    }
    if length == 0 { Ok(()) } else { Err(Failed) }
}

fn dac(src: &mut Source<'_>) -> Read<()> {
    let mut length = src.two() - 2;
    while length > 0 {
        let index = src.byte();
        let value = src.byte();
        length -= 2;
        if index >= 32 || (index < 16 && (value & 0x0F) > (value >> 4)) {
            return Err(Failed);
        }
    }
    if length == 0 { Ok(()) } else { Err(Failed) }
}

fn skip_variable(src: &mut Source<'_>, interesting: bool) {
    let mut length = src.two() - 2;
    if interesting {
        let look = length.clamp(0, 14);
        for _ in 0..look {
            src.byte();
        }
        length -= look;
    }
    if length > 0 {
        src.skip(length);
    }
}

fn save_app2(src: &mut Source<'_>, saved: &mut Vec<Vec<u8>>) {
    let length = src.two() - 2;
    if length >= 0 {
        let data: Vec<u8> = (0..length).map(|_| src.byte()).collect();
        saved.push(data);
    }
}

fn next_marker(src: &mut Source<'_>) -> u8 {
    loop {
        while src.byte() != 0xFF {}
        let mut c = src.byte();
        while c == 0xFF {
            c = src.byte();
        }
        if c != 0 {
            return c;
        }
    }
}

fn read_header(data: &[u8], at: usize) -> Read<Header> {
    let mut src = Source { data, at, fake: &[] };
    if src.byte() != 0xFF || src.byte() != SOI {
        return Err(Failed);
    }
    let (mut frame, mut saved) = (Frame::default(), Vec::new());
    loop {
        match next_marker(&mut src) {
            SOI | 0xC5..=0xC8 | 0xCD..=0xCF => return Err(Failed),
            0xC0 | 0xC1 | 0xC2 | 0xC9 | 0xCA => sof(&mut src, &mut frame, false)?,
            0xC3 | 0xCB => sof(&mut src, &mut frame, true)?,
            0xDA => {
                sos(&mut src, &frame)?;
                return setup(&frame).map(|()| Header::Image {
                    width: frame.width,
                    height: frame.height,
                    icc: saved,
                });
            }
            EOI if frame.seen => return Err(Failed),
            EOI => return Ok(Header::TablesOnly),
            0xCC => dac(&mut src)?,
            0xC4 => dht(&mut src)?,
            0xDB => dqt(&mut src)?,
            0xDD if src.two() != 4 => return Err(Failed),
            0xDD => {
                src.two();
            }
            APP2 => save_app2(&mut src, &mut saved),
            0xE0 | 0xEE => skip_variable(&mut src, true),
            0xE1..=0xEF | 0xFE | 0xDC => skip_variable(&mut src, false),
            0xD0..=0xD7 | 0x01 => {}
            _ => return Err(Failed),
        }
    }
}

fn setup(frame: &Frame) -> Read<()> {
    let precision_ok = if frame.lossless {
        (2..=16).contains(&frame.precision)
    } else {
        matches!(frame.precision, 8 | 12)
    };
    let sampling_ok = frame
        .sampling
        .iter()
        .all(|(h, v)| (1..=4).contains(h) && (1..=4).contains(v));
    let ok = frame.height <= 65500 && frame.width <= 65500 && precision_ok && frame.ids.len() <= 10 && sampling_ok;
    if ok { Ok(()) } else { Err(Failed) }
}

fn icc_profile(saved: &[Vec<u8>]) -> Read<Option<Vec<u8>>> {
    let mut chunks: Vec<Option<&[u8]>> = vec![None; 256];
    let (mut count, mut found) = (0, 0);
    for data in saved.iter().filter(|d| d.starts_with(b"ICC_PROFILE\0")) {
        let Some(&[.., seq, total]) = data.first_chunk::<14>() else {
            continue;
        };
        if count == 0 {
            count = usize::from(total);
        } else if count != usize::from(total) {
            return Err(Failed);
        }
        let seq = usize::from(seq);
        let slot = chunks.get_mut(seq).ok_or(Failed)?;
        if seq > count || slot.is_some() {
            return Err(Failed);
        }
        *slot = Some(data);
        found += 1;
    }
    if count == 0 {
        return Ok(None);
    }
    if count != found {
        return Err(Failed);
    }
    let first = usize::from(matches!(chunks.first(), Some(None)));
    let mut profile = Vec::new();
    for chunk in chunks.get(first..found + first).ok_or(Failed)? {
        let data = chunk.ok_or(Failed)?;
        if data.len() > 65533 {
            return Err(Failed);
        }
        profile.extend_from_slice(data.get(14..).ok_or(Failed)?);
    }
    if profile.is_empty() {
        Err(Failed)
    } else {
        Ok(Some(profile))
    }
}

fn stream_tables(data: &[u8]) -> Option<usize> {
    if data.get(2) != Some(&0xFF) {
        return None;
    }
    let mut at = 2;
    loop {
        while *data.get(at)? != 0xFF {
            at += 1;
        }
        while data.get(at) == Some(&0xFF) {
            at += 1;
        }
        let Some(&marker) = data.get(at) else {
            return Some(data.len());
        };
        at += 1;
        let identifier = |name: &[u8]| data.get(at + 2..at + 2 + name.len()) == Some(name);
        match marker {
            EOI => return Some(at),
            0x00 | 0xD0..=0xD7 => {}
            0xC0..=0xC2 | 0xDA => return None,
            0xE0 if identifier(b"JFIF\0") || identifier(b"JFXX\0") => return None,
            APP2 if identifier(b"ICC_PROFILE\0") => return None,
            0xEE if identifier(b"Adobe") => return None,
            _ => {
                let length = usize::from(u16::from_be_bytes([*data.get(at)?, *data.get(at + 1)?]));
                at = at.checked_add(length).filter(|end| *end <= data.len())?;
            }
        }
    }
}

fn has_next_image(data: &[u8], from: usize) -> bool {
    data.get(from..)
        .is_some_and(|rest| rest.windows(2).any(|w| w == [0xFF, SOI]))
}

pub(super) fn size(data: &[u8]) -> Read<(i32, i32)> {
    let header = match read_header(data, 0)? {
        Header::TablesOnly => {
            let at = stream_tables(data).ok_or(Failed)?;
            if !has_next_image(data, at) {
                return Err(Failed);
            }
            read_header(data, at)?
        }
        image @ Header::Image { .. } => image,
    };
    let Header::Image { width, height, icc } = header else {
        return Err(Failed);
    };
    if let Some(profile) = icc_profile(&icc)?
        && icc::profile(&profile).is_some_and(|p| !p.makes_colour_space())
    {
        return Err(Failed);
    }
    Ok((
        i32::try_from(width).map_err(|_| Failed)?,
        i32::try_from(height).map_err(|_| Failed)?,
    ))
}
