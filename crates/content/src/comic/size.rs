mod bmp;
mod gif;
mod icc;
mod jpeg;
mod png;
mod tiff;
mod webp;

use wordperch_core::numeric::Approx;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Failed;

pub(crate) type Read<T> = Result<T, Failed>;

fn wide(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

#[derive(Debug, Clone)]
pub(crate) struct Input<'a> {
    data: &'a [u8],
    pos: u64,
    big_endian: bool,
}

impl<'a> Input<'a> {
    pub(crate) fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            big_endian: true,
        }
    }

    pub(crate) fn len(&self) -> u64 {
        wide(self.data.len())
    }

    pub(crate) fn pos(&self) -> u64 {
        self.pos
    }

    pub(crate) fn set_big_endian(&mut self, big: bool) {
        self.big_endian = big;
    }

    pub(crate) fn seek(&mut self, to: i64) -> Read<()> {
        self.pos = u64::try_from(to).map_err(|_| Failed)?;
        Ok(())
    }

    pub(crate) fn skip(&mut self, n: i64) -> Read<()> {
        let to = i64::try_from(self.pos)
            .map_err(|_| Failed)?
            .checked_add(n)
            .ok_or(Failed)?;
        self.seek(to)
    }

    pub(crate) fn bytes(&mut self, n: u64) -> Read<&'a [u8]> {
        if n == 0 {
            return Ok(&[]);
        }
        let end = self.pos.checked_add(n).ok_or(Failed)?;
        if end > self.len() {
            self.pos = self.pos.max(self.len());
            return Err(Failed);
        }
        let start = usize::try_from(self.pos).map_err(|_| Failed)?;
        self.pos = end;
        self.data
            .get(start..start + usize::try_from(n).map_err(|_| Failed)?)
            .ok_or(Failed)
    }

    pub(crate) fn some(&mut self, n: usize) -> &'a [u8] {
        let start = usize::try_from(self.pos).unwrap_or(usize::MAX).min(self.data.len());
        let end = start.saturating_add(n).min(self.data.len());
        if end > start {
            self.pos = wide(end);
        }
        self.data.get(start..end).unwrap_or_default()
    }

    pub(crate) fn u8(&mut self) -> Read<u8> {
        self.bytes(1)?.first().copied().ok_or(Failed)
    }

    fn array<const N: usize>(&mut self) -> Read<[u8; N]> {
        let mut out: [u8; N] = *self.bytes(wide(N))?.first_chunk().ok_or(Failed)?;
        if !self.big_endian {
            out.reverse();
        }
        Ok(out)
    }

    pub(crate) fn u16(&mut self) -> Read<u16> {
        self.array().map(u16::from_be_bytes)
    }

    pub(crate) fn i16(&mut self) -> Read<i16> {
        self.array().map(i16::from_be_bytes)
    }

    pub(crate) fn u32(&mut self) -> Read<u32> {
        self.array().map(u32::from_be_bytes)
    }

    pub(crate) fn i32(&mut self) -> Read<i32> {
        self.array().map(i32::from_be_bytes)
    }

    pub(crate) fn u64(&mut self) -> Read<u64> {
        self.array().map(u64::from_be_bytes)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Tiff,
    Bmp,
    Wbmp(i32, i32),
    WebP,
    Gif,
    Png,
    Jpeg,
}

fn multi_byte(input: &mut Input<'_>) -> Read<i32> {
    let mut value = i32::from(input.u8()?.cast_signed());
    let mut result = value & 0x7f;
    while value & 0x80 == 0x80 {
        result <<= 7;
        value = i32::from(input.u8()?.cast_signed());
        result |= value & 0x7f;
    }
    Ok(result)
}

fn wbmp(data: &[u8]) -> Option<(i32, i32)> {
    let mut input = Input::new(data);
    if input.u8().ok()? != 0 || input.u8().ok()? != 0 {
        return None;
    }
    let width = multi_byte(&mut input).ok()?;
    let height = multi_byte(&mut input).ok()?;
    (width > 0 && height > 0 && width < 1024 && height < 768).then_some((width, height))
}

fn format(data: &[u8]) -> Option<Format> {
    if data.len() < 4 {
        return None;
    }
    if data.starts_with(b"II*\0") || data.starts_with(b"MM\0*") {
        return Some(Format::Tiff);
    }
    if data.starts_with(b"BM") {
        return Some(Format::Bmp);
    }
    if let Some((w, h)) = wbmp(data) {
        return Some(Format::Wbmp(w, h));
    }
    if webp::can_decode(data) {
        return Some(Format::WebP);
    }
    if data.len() < 6 {
        return None;
    }
    if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        return Some(Format::Gif);
    }
    if data.len() < 8 {
        return None;
    }
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some(Format::Png);
    }
    data.starts_with(&[0xFF, 0xD8]).then_some(Format::Jpeg)
}

pub fn size(data: &[u8]) -> Option<(f32, f32)> {
    dimensions(data).map(|(width, height)| (width.approx(), height.approx()))
}

pub fn dimensions(data: &[u8]) -> Option<(i32, i32)> {
    let (width, height) = match format(data)? {
        Format::Tiff => tiff::size(data),
        Format::Bmp => bmp::size(data),
        Format::Wbmp(w, h) => Ok((w, h)),
        Format::WebP => webp::size(data),
        Format::Gif => gif::size(data),
        Format::Png => png::size(data),
        Format::Jpeg => jpeg::size(data),
    }
    .ok()?;
    (width > 0 && height > 0).then_some((width, height))
}
