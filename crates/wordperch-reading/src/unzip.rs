//! An export's ZIP read as `importArchive` reads it with the JDK's `ZipInputStream`: entry by entry from the local
//! headers, each one stepped over (`closeEntry`, which reads it to its end and checks it) until the first named
//! `wordperch.json` in any folder, which is read for at most 32 MiB (`readNBytes`). Whatever Java's reader throws on
//! the way is [`Thrown`], with the message it carries: a name that isn't UTF-8, an encrypted entry, a data
//! descriptor on a stored one, another method, a checksum or size that doesn't match, the bytes running out, or
//! zlib's message for a corrupt stream ([`crate::inflate`]).

use wordperch_domain::java;

use crate::inflate::{End, Halt, Output, inflate};

/// An exception from `ZipInputStream`: its message, or `None` for an `EOFException` without one (the bytes ran out
/// inside a header or a data descriptor).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Thrown(pub(crate) Option<String>);

impl Thrown {
    fn says(message: impl Into<String>) -> Self {
        Self(Some(message.into()))
    }
}

const LOCAL: &[u8] = b"PK\x03\x04";
/// A data descriptor's optional signature.
const DESCRIPTOR: i64 = 0x0807_4b50;
/// A local header's size that is in the ZIP64 extra field instead.
const ZIP64_MAGIC: i64 = 0xFFFF_FFFF;
/// The most `importArchive` reads of its entry.
const MAX_ENTRY: usize = 32 << 20;

fn u16_at(bytes: &[u8], at: usize) -> usize {
    usize::from(u16::from_le_bytes([bytes[at], bytes[at + 1]]))
}

fn u32_at(bytes: &[u8], at: usize) -> i64 {
    i64::from(u32::from_le_bytes([
        bytes[at],
        bytes[at + 1],
        bytes[at + 2],
        bytes[at + 3],
    ]))
}

/// `get64`: eight bytes as Java's signed `long`.
fn i64_at(bytes: &[u8], at: usize) -> i64 {
    let mut word = [0; 8];
    word.copy_from_slice(&bytes[at..at + 8]);
    i64::from_le_bytes(word)
}

/// A local header as `readLOC` reads it. Sizes and checksum are Java's `long`s, `-1` until known.
struct Entry {
    name: String,
    method: usize,
    descriptor: bool,
    crc: i64,
    packed: i64,
    size: i64,
    data: usize,
}

/// The text of `wordperch.json` in `zip` (decoded as `decodeToString` decodes it), `None` without one.
pub(crate) fn archive_text(zip: &[u8]) -> Result<Option<String>, Thrown> {
    let mut at = 0;
    while let Some(entry) = header(zip, at)? {
        let wanted = entry.name.rsplit('/').next() == Some("wordperch.json");
        let (bytes, next) = read(zip, &entry, wanted.then_some(MAX_ENTRY))?;
        if wanted {
            return Ok(Some(java::utf8::lossy(&bytes)));
        }
        at = next;
    }
    Ok(None)
}

/// `readLOC` at `at`: `None` where the entries end (fewer than 30 bytes, or no local header's signature).
fn header(zip: &[u8], at: usize) -> Result<Option<Entry>, Thrown> {
    let Some(head) = zip.get(at..at + 30).filter(|h| h.starts_with(LOCAL)) else {
        return Ok(None);
    };
    let flags = u16_at(head, 6);
    let name_end = at + 30 + u16_at(head, 26);
    let name = zip.get(at + 30..name_end).ok_or(Thrown(None))?;
    let name = java::utf8::no_replacement(name)
        .map_err(|(off, length)| Thrown::says(format!("malformed input off : {off}, length : {length}")))?;
    if flags & 1 != 0 {
        return Err(Thrown::says("encrypted ZIP entry not supported"));
    }
    let (method, descriptor) = (u16_at(head, 8), flags & 8 != 0);
    let (crc, mut packed, mut size) = if descriptor {
        if method != 8 {
            return Err(Thrown::says("only DEFLATED entries can have EXT descriptor"));
        }
        (-1, -1, -1)
    } else {
        (u32_at(head, 14), u32_at(head, 18), u32_at(head, 22))
    };
    let data = name_end + u16_at(head, 28);
    let extra = zip.get(name_end..data).ok_or(Thrown(None))?;
    if packed == ZIP64_MAGIC || size == ZIP64_MAGIC {
        // `setExtra0`: a ZIP64 field of at least 16 bytes gives both sizes.
        let mut off = 0;
        while off + 4 < extra.len() {
            let (tag, length) = (u16_at(extra, off), u16_at(extra, off + 2));
            off += 4;
            if off + length > extra.len() {
                break;
            }
            if tag == 1 && length >= 16 {
                (size, packed) = (i64_at(extra, off), i64_at(extra, off + 8));
            }
            off += length;
        }
    }
    Ok(Some(Entry {
        name: name.to_owned(),
        method,
        descriptor,
        crc,
        packed,
        size,
        data,
    }))
}

/// An entry read through: its bytes when `keep` asks for them (up to that many) and where the next header starts.
fn read(zip: &[u8], entry: &Entry, keep: Option<usize>) -> Result<(Vec<u8>, usize), Thrown> {
    match entry.method {
        0 => stored(zip, entry, keep),
        8 => deflated(zip, entry, keep),
        _ => Err(Thrown::says("invalid compression method")),
    }
}

/// A stored entry is its header's size in bytes, whatever its compressed size says; one of no size (or a negative
/// one) isn't read or checked, nor is one cut short by `keep`.
fn stored(zip: &[u8], entry: &Entry, keep: Option<usize>) -> Result<(Vec<u8>, usize), Thrown> {
    let Ok(size) = usize::try_from(entry.size) else {
        return Ok((Vec::new(), entry.data));
    };
    let wanted = keep.map_or(size, |keep| size.min(keep));
    let bytes = zip
        .get(entry.data..entry.data + wanted)
        .ok_or_else(|| Thrown::says("unexpected EOF"))?;
    let crc = i64::from(crc32fast::hash(bytes));
    if wanted == size && size > 0 && crc != entry.crc {
        return Err(Thrown::says(format!(
            "invalid entry CRC (expected 0x{:x} but got 0x{crc:x})",
            entry.crc
        )));
    }
    let bytes = if keep.is_some() { bytes.to_vec() } else { Vec::new() };
    Ok((bytes, entry.data + wanted))
}

/// A deflated entry: its stream inflated to its end, then `readEnd`'s checks against the data descriptor or the
/// header, in Java's order (size, compressed size, checksum).
fn deflated(zip: &[u8], entry: &Entry, keep: Option<usize>) -> Result<(Vec<u8>, usize), Thrown> {
    let mut out = Output::new(keep);
    let used = match inflate(&zip[entry.data.min(zip.len())..], &mut out) {
        Ok(End::Stream(used)) => used,
        Ok(End::Full) => return Ok((out.finish().0, zip.len())),
        Err(Halt::Eof) => return Err(Thrown::says("Unexpected end of ZLIB input stream")),
        Err(Halt::Corrupt(message)) => return Err(Thrown::says(message)),
    };
    let (written, read) = (out.total(), used as u64);
    let mut next = entry.data + used;
    let (crc, packed, size) = if entry.descriptor {
        descriptor(zip, &mut next, written > 0xFFFF_FFFF || read > 0xFFFF_FFFF)?
    } else {
        (entry.crc, entry.packed, entry.size)
    };
    let (bytes, got) = out.finish();
    if u64::try_from(size).ok() != Some(written) {
        return Err(Thrown::says(format!(
            "invalid entry size (expected {size} but got {written} bytes)"
        )));
    }
    if u64::try_from(packed).ok() != Some(read) {
        return Err(Thrown::says(format!(
            "invalid entry compressed size (expected {packed} but got {read} bytes)"
        )));
    }
    if crc != i64::from(got) {
        return Err(Thrown::says(format!(
            "invalid entry CRC (expected 0x{crc:x} but got 0x{got:x})"
        )));
    }
    Ok((bytes, next))
}

/// `readEnd`'s data descriptor at `next`: checksum, compressed size and size, with or without its signature, in
/// ZIP64's wider form after more than 4 GiB. Java reads the full length either way, and puts back what an unsigned
/// one didn't use.
fn descriptor(zip: &[u8], next: &mut usize, wide: bool) -> Result<(i64, i64, i64), Thrown> {
    let length = if wide { 24 } else { 16 };
    let d = zip.get(*next..*next + length).ok_or(Thrown(None))?;
    let signed = u32_at(d, 0) == DESCRIPTOR;
    let o = usize::from(signed) * 4;
    let read = if wide {
        (u32_at(d, o), i64_at(d, o + 4), i64_at(d, o + 12))
    } else {
        (u32_at(d, o), u32_at(d, o + 4), u32_at(d, o + 8))
    };
    *next += length - if signed { 0 } else { 4 };
    Ok(read)
}

#[cfg(test)]
mod tests;
