//! A picture's width and height from its header, as `Comic.size` reads them with `javax.imageio` on JDK 17: which
//! pictures are a comic's pages, and the size each has in its layout, depend on exactly what `ImageIO` accepts.
//!
//! `ImageIO.getImageReaders` asks each reader whether it can decode the stream in their registration order (TIFF,
//! BMP, WBMP, WebP from `TwelveMonkeys` 3.12, GIF, PNG, JPEG) and the first that says yes is the only one tried.
//! Each module here ports that reader's `getWidth(0)` and `getHeight(0)`, step for step where a step can fail: the
//! stream is `TwelveMonkeys`' `BufferedChannelImageInputStream` over the picture's bytes, of unknown length ([`Input`]).
//! The JPEG reader is libjpeg-turbo 3.1's marker reader with the JDK's source manager and ICC checks. Three things
//! are approximated and documented in `docs/v2.0/platform/rust-server.md`: an ICC profile is checked as
//! `ICC_Profile.getInstance` checks its header, not loaded by `LittleCMS`; a TIFF is read as far as its first IFD's
//! size fields; a JPEG that starts with a tables-only stream has its tables read by the native reader's rules.

mod bmp;
mod gif;
mod icc;
mod jpeg;
mod png;
mod tiff;
mod webp;

/// Any exception a reader throws while reading the header: `Comic.size` answers `null` for all of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Failed;

pub(crate) type Read<T> = Result<T, Failed>;

/// An `ImageInputStream` over a picture whose length it doesn't know (`length()` is -1): a read that runs out
/// moves to the end and throws, a seek past the end is allowed, and every read there throws.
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
        self.data.len() as u64
    }

    pub(crate) fn pos(&self) -> u64 {
        self.pos
    }

    pub(crate) fn set_big_endian(&mut self, big: bool) {
        self.big_endian = big;
    }

    /// `seek`: anywhere at or after the start.
    pub(crate) fn seek(&mut self, to: i64) -> Read<()> {
        self.pos = u64::try_from(to).map_err(|_| Failed)?;
        Ok(())
    }

    /// `skipBytes`: a seek from here, which never fails forward.
    pub(crate) fn skip(&mut self, n: i64) -> Read<()> {
        let to = i64::try_from(self.pos)
            .map_err(|_| Failed)?
            .checked_add(n)
            .ok_or(Failed)?;
        self.seek(to)
    }

    /// `readFully`: `n` bytes, or the end and an `EOFException`.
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
        Ok(&self.data[start..start + usize::try_from(n).map_err(|_| Failed)?])
    }

    /// `read(byte[])`: as many of `n` bytes as there are, none at the end.
    pub(crate) fn some(&mut self, n: usize) -> &'a [u8] {
        let start = usize::try_from(self.pos).unwrap_or(usize::MAX).min(self.data.len());
        let end = start.saturating_add(n).min(self.data.len());
        if end > start {
            self.pos = end as u64;
        }
        &self.data[start..end]
    }

    pub(crate) fn u8(&mut self) -> Read<u8> {
        Ok(self.bytes(1)?[0])
    }

    fn array<const N: usize>(&mut self) -> Read<[u8; N]> {
        let mut out = [0; N];
        out.copy_from_slice(self.bytes(N as u64)?);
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

/// The reader `ImageIO.getImageReaders` picks for a picture.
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

/// `ReaderUtil.readMultiByteInteger`: seven bits a byte, high bit set while more follow (bytes are signed).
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

/// `WBMPImageReaderSpi.canDecodeInput` with no stream length: type 0, no extension headers and a small picture.
/// Its header is all the reader reads, so the size comes with the answer.
fn wbmp(data: &[u8]) -> Option<(i32, i32)> {
    let mut input = Input::new(data);
    if input.u8().ok()? != 0 || input.u8().ok()? != 0 {
        return None;
    }
    let width = multi_byte(&mut input).ok()?;
    let height = multi_byte(&mut input).ok()?;
    (width > 0 && height > 0 && width < 1024 && height < 768).then_some((width, height))
}

/// Which reader says it can decode `data`. Each `canDecodeInput` reads from the start and resets, except where a
/// `readFully` runs out: then the stream is left at its end and every later reader sees nothing.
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

/// `Comic.size`: a picture's width and height, from its header, when `ImageIO` reads both and both are positive.
#[allow(clippy::cast_precision_loss, reason = "Kotlin's Int.toFloat()")]
pub fn size(data: &[u8]) -> Option<(f32, f32)> {
    dimensions(data).map(|(width, height)| (width as f32, height as f32))
}

/// A picture's width and height in pixels as `ImageReader.getWidth(0)` and `getHeight(0)` give them, when both
/// are read and positive.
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
