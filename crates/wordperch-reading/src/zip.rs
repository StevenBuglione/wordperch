//! A ZIP archive written in one go, for the export (Kotlin's `ZipOutputStream`): each entry DEFLATE-compressed, with
//! its sizes and CRC in the local header, then the central directory. Names are UTF-8, flagged as such when they
//! aren't ASCII. Entry times are the export's own time in UTC.
//!
//! The bytes differ from Kotlin's (its entries carry data descriptors and local times), but the entries, their order
//! and their contents are the same.

use wordperch_domain::java;

/// What the format can hold without ZIP64: fewer than 65 535 entries, and under 4 GiB in all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooLarge;

fn u16_of(value: usize) -> Result<u16, TooLarge> {
    u16::try_from(value).map_err(|_| TooLarge)
}

fn u32_of(value: usize) -> Result<u32, TooLarge> {
    u32::try_from(value).map_err(|_| TooLarge)
}

/// The MS-DOS date and time of `seconds` (UTC), as ZIP headers keep them.
fn dos_time(seconds: i64) -> (u16, u16) {
    let (year, month, day) = java::civil(seconds.div_euclid(86_400));
    let time = seconds.rem_euclid(86_400);
    let year = u16::try_from(year.clamp(1980, 2107) - 1980).unwrap_or(0);
    let date = (year << 9) | (u16::try_from(month).unwrap_or(1) << 5) | u16::try_from(day).unwrap_or(1);
    let clock = u16::try_from(((time / 3600) << 11) | ((time % 3600 / 60) << 5) | ((time % 60) / 2)).unwrap_or(0);
    (clock, date)
}

/// A ZIP of `entries` (name, contents), in order, dated `seconds`.
pub fn write(entries: &[(String, Vec<u8>)], seconds: i64) -> Result<Vec<u8>, TooLarge> {
    let (clock, date) = dos_time(seconds);
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let compressed = miniz_oxide::deflate::compress_to_vec(data, 6);
        let crc = crc32fast::hash(data);
        let flags: u16 = if name.is_ascii() { 0 } else { 0x0800 };
        let offset = u32_of(out.len())?;
        let header = |signature: u32, central: bool| -> Result<Vec<u8>, TooLarge> {
            let mut h = Vec::with_capacity(46 + name.len());
            h.extend_from_slice(&signature.to_le_bytes());
            if central {
                h.extend_from_slice(&20u16.to_le_bytes());
            }
            for value in [20u16, flags, 8, clock, date] {
                h.extend_from_slice(&value.to_le_bytes());
            }
            for value in [crc, u32_of(compressed.len())?, u32_of(data.len())?] {
                h.extend_from_slice(&value.to_le_bytes());
            }
            h.extend_from_slice(&u16_of(name.len())?.to_le_bytes());
            h.extend_from_slice(&0u16.to_le_bytes());
            if central {
                // Comment length, disk, internal and external attributes, then the local header's offset.
                h.extend_from_slice(&[0; 10]);
                h.extend_from_slice(&offset.to_le_bytes());
            }
            h.extend_from_slice(name.as_bytes());
            Ok(h)
        };
        out.extend_from_slice(&header(0x0403_4b50, false)?);
        out.extend_from_slice(&compressed);
        central.extend_from_slice(&header(0x0201_4b50, true)?);
    }
    let start = u32_of(out.len())?;
    let count = u16_of(entries.len())?;
    let size = u32_of(central.len())?;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    for value in [count, count] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&start.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    u32_of(out.len())?;
    Ok(out)
}

/// The entries of a ZIP, in central-directory order: STORED or DEFLATE, as Java and this module write them. `None`
/// when it isn't one.
pub fn read(zip: &[u8]) -> Option<Vec<(String, Vec<u8>)>> {
    let le16 =
        |at: usize| -> Option<usize> { Some(usize::from(u16::from_le_bytes(zip.get(at..at + 2)?.try_into().ok()?))) };
    let le32 = |at: usize| -> Option<usize> {
        usize::try_from(u32::from_le_bytes(zip.get(at..at + 4)?.try_into().ok()?)).ok()
    };
    let end = (0..=zip.len().checked_sub(22)?)
        .rev()
        .find(|&at| zip[at..at + 4] == 0x0605_4b50u32.to_le_bytes())?;
    let (count, mut at) = (le16(end + 10)?, le32(end + 16)?);
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        if zip.get(at..at + 4)? != 0x0201_4b50u32.to_le_bytes() {
            return None;
        }
        let (method, size) = (le16(at + 10)?, le32(at + 20)?);
        let (name_length, extra, comment) = (le16(at + 28)?, le16(at + 30)?, le16(at + 32)?);
        let local = le32(at + 42)?;
        let name = String::from_utf8_lossy(zip.get(at + 46..at + 46 + name_length)?).into_owned();
        let data_at = local + 30 + le16(local + 26)? + le16(local + 28)?;
        let raw = zip.get(data_at..data_at + size)?;
        let data = match method {
            0 => raw.to_vec(),
            8 => miniz_oxide::inflate::decompress_to_vec(raw).ok()?,
            _ => return None,
        };
        out.push((name, data));
        at += 46 + name_length + extra + comment;
    }
    Some(out)
}
