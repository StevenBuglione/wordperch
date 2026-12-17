//! The plain OpenType container, read and written as the Kotlin server's `Sfnt` does.

#![allow(
    clippy::cast_possible_truncation,
    reason = "a port of JVM arithmetic: Java's narrowing casts truncate exactly as `as` does"
)]

use std::collections::{BTreeMap, HashMap};

use super::Refusal;

/// A table's place in the file.
pub(crate) type Span = std::ops::Range<usize>;

/// `Sfnt.tables`: every table by tag (the last of a tag listed twice). A list that's empty, longer than 200 or past
/// the end, or a table past the end, refuses the font.
pub(crate) fn tables(sfnt: &[u8]) -> Result<HashMap<[u8; 4], Span>, Refusal> {
    if sfnt.len() < 12 {
        return Err(Refusal::Unreadable);
    }
    let n = usize::from(u16::from_be_bytes([sfnt[4], sfnt[5]]));
    if n == 0 || n > 200 || 12 + 16 * n > sfnt.len() {
        return Err(Refusal::Unreadable);
    }
    let mut tables = HashMap::new();
    for i in 0..n {
        let at = 12 + 16 * i;
        let tag = [sfnt[at], sfnt[at + 1], sfnt[at + 2], sfnt[at + 3]];
        let offset = u32_at(sfnt, at + 8) as usize;
        let length = u32_at(sfnt, at + 12) as usize;
        if offset + length > sfnt.len() {
            return Err(Refusal::Unreadable);
        }
        tables.insert(tag, offset..offset + length);
    }
    Ok(tables)
}

pub(crate) fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// `Sfnt.write`: one font file from its `flavor` and tables, in tag order, each padded to four bytes and with its
/// checksum, and `head`'s checksum adjustment set for the whole file.
pub(crate) fn write(flavor: u32, mut tables: BTreeMap<[u8; 4], Vec<u8>>) -> Vec<u8> {
    let n = tables.len();
    let (mut pow, mut log) = (1usize, 0u16);
    while pow * 2 <= n {
        pow *= 2;
        log += 1;
    }
    let mut offset = 12 + 16 * n;
    let mut offsets = Vec::with_capacity(n);
    for data in tables.values() {
        offsets.push(offset);
        offset += (data.len() + 3) & !3;
    }
    let mut out = Vec::with_capacity(offset);
    out.extend(flavor.to_be_bytes());
    for value in [n, pow * 16, usize::from(log), (n * 16).wrapping_sub(pow * 16)] {
        out.extend((value as u16).to_be_bytes());
    }
    let mut head = None;
    for ((tag, data), &at) in tables.iter_mut().zip(&offsets) {
        if tag == b"head" {
            head = Some((at, data.len()));
            if data.len() >= 12 {
                data[8..12].fill(0);
            }
        }
        out.extend(tag);
        out.extend(checksum(data).to_be_bytes());
        out.extend((at as u32).to_be_bytes());
        out.extend((data.len() as u32).to_be_bytes());
    }
    for data in tables.values() {
        out.extend(data);
        out.resize((out.len() + 3) & !3, 0);
    }
    if let Some((at, len)) = head
        && len >= 12
    {
        let adjustment = 0xB1B0_AFBA_u32.wrapping_sub(checksum(&out));
        out[at + 8..at + 12].copy_from_slice(&adjustment.to_be_bytes());
    }
    out
}

/// The sum of the big-endian words, the last padded with zeros.
fn checksum(data: &[u8]) -> u32 {
    data.chunks(4).fold(0u32, |sum, word| {
        let mut padded = [0u8; 4];
        padded[..word.len()].copy_from_slice(word);
        sum.wrapping_add(u32::from_be_bytes(padded))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_sorted_padded_tables_with_checksums() {
        let tables = BTreeMap::from([(*b"name", vec![1, 2, 3]), (*b"head", vec![0xFF; 12])]);
        let out = write(0x0001_0000, tables);
        assert_eq!(out.len(), 12 + 32 + 12 + 4);
        assert_eq!(&out[12..16], b"head");
        assert_eq!(&out[28..32], b"name");
        assert_eq!(&out[4..12], &[0, 2, 0, 32, 0, 1, 0, 0]);
        assert_eq!(checksum(&out), 0xB1B0_AFBA);
        assert_eq!(checksum(&[1, 2, 3]), 0x0102_0300);
    }
}
