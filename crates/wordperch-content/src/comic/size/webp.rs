//! `TwelveMonkeys` 3.12's `WebPImageReader` (the plugin on the server's class path): the RIFF header, the first
//! chunk, and for an animation its first frame, read through its `LSBBitReader` exactly as that reader moves the
//! stream.

use super::icc;
use super::{Failed, Input, Read};

const VP8: u32 = u32::from_le_bytes(*b"VP8 ");
const VP8L: u32 = u32::from_le_bytes(*b"VP8L");
const VP8X: u32 = u32::from_le_bytes(*b"VP8X");
const ICCP: u32 = u32::from_le_bytes(*b"ICCP");
const ANMF: u32 = u32::from_le_bytes(*b"ANMF");

/// `WebPImageReaderSpi.canDecode`: RIFF, a length, WEBP and a chunk it knows.
pub(super) fn can_decode(data: &[u8]) -> bool {
    data.len() >= 16
        && data.starts_with(b"RIFF")
        && &data[8..12] == b"WEBP"
        && matches!(
            u32::from_le_bytes([data[12], data[13], data[14], data[15]]),
            VP8 | VP8L | VP8X
        )
}

/// `LSBBitReader`: a 64-bit window on the stream, least significant bit first, that keeps the stream at the byte
/// its next bit is in.
struct Bits {
    buffer: u64,
    offset: u32,
    position: i64,
}

impl Bits {
    fn new() -> Self {
        Self {
            buffer: 0,
            offset: 64,
            position: -1,
        }
    }

    fn reset(&mut self, input: &mut Input<'_>) -> Read<()> {
        let at = i64::try_from(input.pos()).map_err(|_| Failed)?;
        if let Ok(word) = input.u64() {
            self.buffer = word;
            self.offset = 0;
            self.position = at;
            input.seek(at)
        } else {
            self.position = at - 8;
            self.offset = 64;
            self.refill(input)
        }
    }

    fn refill(&mut self, input: &mut Input<'_>) -> Read<()> {
        input.u64()?;
        while self.offset >= 8 {
            let Ok(byte) = input.u8() else {
                return input.seek(self.position);
            };
            self.buffer = (u64::from(byte) << 56) | (self.buffer >> 8);
            self.position += 1;
            self.offset -= 8;
        }
        input.seek(self.position)
    }

    fn read(&mut self, input: &mut Input<'_>, n: u32) -> Read<u64> {
        if i64::try_from(input.pos()).ok() != Some(self.position) {
            self.reset(input)?;
        }
        let value = (self.buffer >> (self.offset & 63)) & ((1 << n) - 1);
        self.offset += n;
        if self.offset >= 8 {
            self.refill(input)?;
        }
        Ok(value)
    }
}

/// The first chunk: its kind, where its data starts, its length, and the size it gives (animations aside).
struct Header {
    animated: bool,
    start: i64,
    length: i64,
    file_size: i64,
    width: i32,
    height: i32,
}

#[allow(clippy::cast_possible_truncation, reason = "readBits(n).toInt() of at most 24 bits")]
fn extended(input: &mut Input<'_>, bits: &mut Bits, header: &mut Header) -> Read<()> {
    if header.length != 10 || bits.read(input, 1)? != 0 {
        return Err(Failed);
    }
    header.animated = bits.read(input, 1)? == 1;
    bits.read(input, 1)?;
    bits.read(input, 1)?;
    bits.read(input, 1)?;
    let profile = bits.read(input, 1)? == 1;
    if bits.read(input, 26)? != 0 {
        return Err(Failed);
    }
    header.width = 1 + bits.read(input, 24)? as i32;
    header.height = 1 + bits.read(input, 24)? as i32;
    if profile {
        // Chunks are scanned for the profile until one is read; a profile that can't be read refuses the picture.
        while i64::try_from(input.pos()).map_err(|_| Failed)? < header.file_size {
            let fourcc = input.u32()?;
            let length = input.u32()?;
            let start = i64::try_from(input.pos()).map_err(|_| Failed)?;
            if fourcc == ICCP {
                icc::profile(input.bytes(u64::from(length))?).ok_or(Failed)?;
                break;
            }
            input.seek(start + i64::from(length) + i64::from(length & 1))?;
        }
    }
    Ok(())
}

#[allow(clippy::cast_possible_truncation, reason = "readBits(n).toInt() of at most 14 bits")]
fn read_header(input: &mut Input<'_>, bits: &mut Bits) -> Read<Header> {
    input.set_big_endian(false);
    if input.bytes(4)? != b"RIFF" {
        return Err(Failed);
    }
    let file_size = 8 + i64::from(input.u32()?);
    if input.bytes(4)? != b"WEBP" {
        return Err(Failed);
    }
    let fourcc = input.u32()?;
    let length = i64::from(input.u32()?);
    let start = i64::try_from(input.pos()).map_err(|_| Failed)?;
    let mut header = Header {
        animated: false,
        start,
        length,
        file_size,
        width: 0,
        height: 0,
    };
    match fourcc {
        VP8 => {
            if bits.read(input, 1)? != 0 {
                return Err(Failed);
            }
            bits.read(input, 3)?;
            bits.read(input, 1)?;
            bits.read(input, 19)?;
            input.bytes(3)?;
            header.width = i32::from(input.u16()? & 0x3FFF);
            header.height = i32::from(input.u16()? & 0x3FFF);
        }
        VP8L => {
            if input.u8()? != 0x2F {
                return Err(Failed);
            }
            header.width = 1 + bits.read(input, 14)? as i32;
            header.height = 1 + bits.read(input, 14)? as i32;
            bits.read(input, 1)?;
            if bits.read(input, 3)? != 0 {
                return Err(Failed);
            }
        }
        VP8X => extended(input, bits, &mut header)?,
        _ => return Err(Failed),
    }
    Ok(header)
}

/// `readFrame(0)`: the chunks after the header up to the first animation frame, whose size the picture has.
#[allow(clippy::cast_possible_truncation, reason = "readBits(24).toInt()")]
fn first_frame(input: &mut Input<'_>, bits: &mut Bits, header: &Header) -> Read<(i32, i32)> {
    input.seek(header.start + header.length)?;
    while i64::try_from(input.pos()).map_err(|_| Failed)? < header.file_size {
        let fourcc = input.u32()?;
        let length = input.u32()?;
        let start = i64::try_from(input.pos()).map_err(|_| Failed)?;
        if fourcc == ANMF {
            bits.read(input, 24)?;
            bits.read(input, 24)?;
            let width = 1 + bits.read(input, 24)? as i32;
            let height = 1 + bits.read(input, 24)? as i32;
            bits.read(input, 24)?;
            input.u8()?;
            return Ok((width, height));
        }
        input.seek(start + i64::from(length) + i64::from(length & 1))?;
    }
    Err(Failed)
}

pub(super) fn size(data: &[u8]) -> Read<(i32, i32)> {
    let mut input = Input::new(data);
    let mut bits = Bits::new();
    let header = read_header(&mut input, &mut bits)?;
    if header.animated {
        first_frame(&mut input, &mut bits, &header)
    } else {
        Ok((header.width, header.height))
    }
}
