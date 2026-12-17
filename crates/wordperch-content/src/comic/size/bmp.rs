//! `BMPImageReader.readHeader` (JDK 17): the file and info headers, the palette, an embedded colour profile, and
//! the sample and colour models it builds before answering, each of which can refuse the picture.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "Java's int and long arithmetic: narrowing casts wrap as `as` does"
)]

use super::icc::{self, Profile};
use super::{Failed, Input, Read};

const LINKED: i32 = 0x4C49_4E4B;
const EMBEDDED: i32 = 0x4D42_4544;
const JPEG: u32 = 4;
const PNG: u32 = 5;

/// What the header says, as far as the models depend on it.
#[derive(Debug, Default)]
struct Header {
    file_size: u32,
    offset: u32,
    size: u32,
    width: i32,
    height: i32,
    bits: u16,
    compression: u32,
    masks: [i32; 4],
    palette: Vec<u8>,
    /// `metadata.paletteSize`, 0 where no palette was read.
    palette_size: i32,
    colour_space: i32,
    profile_data: i32,
    profile_size: i32,
}

/// `readColorPalette`: `(int)` entries of the bytes between the headers and the bitmap.
fn palette(input: &mut Input<'_>, header: &mut Header, entry: i64) -> Read<()> {
    let entries = ((i64::from(header.offset) - 14 - i64::from(header.size)) / entry) as i32;
    read_palette(input, header, entries.wrapping_mul(entry as i32))?;
    header.palette_size = entries;
    Ok(())
}

fn read_palette(input: &mut Input<'_>, header: &mut Header, length: i32) -> Read<()> {
    let length = u64::try_from(length).map_err(|_| Failed)?;
    header.palette = input.bytes(length)?.to_vec();
    Ok(())
}

fn masks(input: &mut Input<'_>, header: &mut Header, count: usize) -> Read<()> {
    for mask in header.masks.iter_mut().take(count) {
        *mask = input.u32()?.cast_signed();
    }
    Ok(())
}

/// The masks a 16- or 32-bit picture without bit fields has.
fn default_masks(header: &mut Header) {
    match header.bits {
        16 => header.masks[..3].copy_from_slice(&[0x7C00, 0x3E0, 0x1F]),
        32 => header.masks[..3].copy_from_slice(&[0x00FF_0000, 0x0000_FF00, 0x0000_00FF]),
        _ => {}
    }
}

/// The version 3 header (40 bytes): its compression decides what follows.
fn info_40(input: &mut Input<'_>, header: &mut Header, colours_used: u32) -> Read<()> {
    match header.compression {
        JPEG | PNG => {}
        0..=2 => {
            if header.offset < header.size + 14 {
                return Err(Failed);
            }
            palette(input, header, 4)?;
            if !matches!(header.bits, 1 | 4 | 8 | 24 | 16 | 32) {
                return Err(Failed);
            }
            default_masks(header);
        }
        3 => {
            if !matches!(header.bits, 16 | 32) {
                return Err(Failed);
            }
            masks(input, header, 3)?;
            if colours_used != 0 {
                read_palette(input, header, (colours_used as i32).wrapping_mul(4))?;
                header.palette_size = colours_used as i32;
            }
        }
        _ => return Err(Failed),
    }
    Ok(())
}

/// The bit depths the 52-, 56-, 108- and 124-byte headers allow, with their default masks for no compression.
fn extended_bits(header: &mut Header) -> Read<()> {
    if matches!(header.compression, JPEG | PNG) {
        return Ok(());
    }
    if !matches!(header.bits, 1 | 4 | 8 | 16 | 24 | 32) {
        return Err(Failed);
    }
    if header.compression == 0 {
        default_masks(header);
    }
    Ok(())
}

/// The version 4 and 5 headers: masks, colour space, end points and gamma, and for version 5 the profile.
fn info_v4(input: &mut Input<'_>, header: &mut Header) -> Read<()> {
    masks(input, header, 4)?;
    let colour_space = input.u32()?;
    for _ in 0..9 {
        input.i32()?;
    }
    for _ in 0..3 {
        input.u32()?;
    }
    if header.size == 124 {
        input.i32()?;
        header.profile_data = input.i32()?;
        header.profile_size = input.i32()?;
        input.skip(4)?;
    }
    header.colour_space = colour_space as i32;
    palette(input, header, 4)?;
    extended_bits(header)
}

fn read_header(input: &mut Input<'_>) -> Read<Header> {
    let mut header = Header::default();
    input.set_big_endian(false);
    if input.some(2) != b"BM" {
        return Err(Failed);
    }
    header.file_size = input.u32()?;
    input.skip(4)?;
    header.offset = input.u32()?;
    header.size = input.u32()?;
    if header.size == 12 {
        header.width = i32::from(input.i16()?);
        header.height = i32::from(input.i16()?);
    } else {
        header.width = input.i32()?;
        header.height = input.i32()?;
    }
    input.u16()?;
    header.bits = input.u16()?;
    if header.size == 12 {
        if !matches!(header.bits, 1 | 4 | 8 | 24) {
            return Err(Failed);
        }
        palette(input, &mut header, 3)?;
        return Ok(header);
    }
    header.compression = input.u32()?;
    input.u32()?;
    input.i32()?;
    input.i32()?;
    let colours_used = input.u32()?;
    input.u32()?;
    match header.size {
        40 => info_40(input, &mut header, colours_used)?,
        52 | 56 => {
            let count = if header.size == 56 { 4 } else { 3 };
            masks(input, &mut header, count)?;
            palette(input, &mut header, 4)?;
            extended_bits(&mut header)?;
        }
        108 | 124 => info_v4(input, &mut header)?,
        _ => return Err(Failed),
    }
    Ok(header)
}

/// The embedded or linked profile is read; an embedded one becomes the colour space (`None`: sRGB).
fn colour_space(input: &mut Input<'_>, header: &Header) -> Read<Option<Profile>> {
    if header.colour_space != LINKED && header.colour_space != EMBEDDED {
        return Ok(None);
    }
    let mark = input.pos();
    input.skip(i64::from(header.profile_data) - i64::from(header.size))?;
    let bytes = input.bytes(u64::try_from(header.profile_size).map_err(|_| Failed)?)?;
    input.seek(i64::try_from(mark).map_err(|_| Failed)?)?;
    if header.colour_space == LINKED {
        // Linked profiles are only loaded with sun.imageio.bmp.enableLinkedProfiles set.
        return Ok(None);
    }
    let profile = icc::profile(bytes).ok_or(Failed)?;
    if profile.makes_colour_space() {
        Ok(Some(profile))
    } else {
        Err(Failed)
    }
}

/// `Integer.bitCount` of a contiguous mask, or -1 for a mask with a gap (`PackedColorModel.countBits`).
fn count_bits(mask: i32) -> i32 {
    if mask == 0 {
        return 0;
    }
    let shifted = mask.cast_unsigned() >> mask.trailing_zeros();
    if shifted & (shifted.wrapping_add(1)) == 0 {
        shifted.count_ones() as i32
    } else {
        -1
    }
}

fn sample_model(width: i32, height: i32) -> bool {
    width > 0 && height > 0 && i64::from(width) * i64::from(height) <= i64::from(i32::MAX)
}

/// `SinglePixelPackedSampleModel` and `DirectColorModel` for packed pixels of `bits` bits.
fn packed(header: &Header, profile: Option<Profile>, bits: i32, alpha: bool) -> bool {
    let masks = &header.masks[..if alpha { 4 } else { 3 }];
    let element = if bits == 16 { 0xFFFF } else { -1 };
    let counts: Vec<i32> = masks.iter().map(|m| count_bits(*m)).collect();
    sample_model(header.width, header.height)
        && masks.iter().all(|m| count_bits(m & element) >= 0)
        && counts.iter().all(|c| *c >= 0)
        && counts.iter().any(|c| *c > 0)
        && profile.is_none_or(Profile::is_rgb)
        && masks.iter().zip(&counts).all(|(m, c)| {
            let offset = if *m == 0 { 0 } else { m.trailing_zeros() as i32 };
            offset + c <= bits
        })
}

/// The models `readHeader` builds last; any constructor that throws refuses the picture.
fn models(header: &Header, profile: Option<Profile>) -> bool {
    let (width, height) = (header.width, header.height);
    match header.bits {
        0 => true,
        _ if matches!(header.compression, JPEG | PNG) => true,
        1 | 4 | 8 => {
            let entry = if header.size == 12 { 3 } else { 4 };
            let entries = (header.palette.len() / entry).min(256);
            let grey = entries == 256
                && (0..256).all(|i| {
                    header.palette[i * entry..i * entry + 3]
                        .iter()
                        .all(|c| usize::from(*c) == i)
                });
            sample_model(width, height) && (grey || entries >= 1)
        }
        16 => packed(header, profile, 16, false),
        32 => packed(header, profile, 32, header.masks[3] != 0),
        _ => {
            let stride = 3 * i64::from(width);
            sample_model(width, height) && stride <= i64::from(i32::MAX / height) && profile.is_none_or(Profile::is_rgb)
        }
    }
}

pub(super) fn size(data: &[u8]) -> Read<(i32, i32)> {
    let mut input = Input::new(data);
    let mut header = read_header(&mut input)?;
    if header.height <= 0 {
        header.height = header.height.wrapping_abs();
    }
    if header.compression == 0 && header.palette_size == 0 && header.bits.cast_signed() >= 16 {
        let pixels = i64::from(header.width)
            .wrapping_mul(i64::from(header.height))
            .wrapping_mul(i64::from(header.bits))
            / 8;
        if pixels > i64::from(header.file_size) - i64::from(header.offset) {
            return Err(Failed);
        }
    }
    let profile = colour_space(&mut input, &header)?;
    if models(&header, profile) {
        Ok((header.width, header.height))
    } else {
        Err(Failed)
    }
}
