use std::collections::{BTreeMap, HashMap};

use wordperch_core::numeric::Wrap;

use super::Refusal;

pub(crate) type Span = std::ops::Range<usize>;

pub(crate) fn tables(sfnt: &[u8]) -> Result<HashMap<[u8; 4], Span>, Refusal> {
    if sfnt.len() < 12 {
        return Err(Refusal::Unreadable);
    }
    let n = usize::from(u16_at(sfnt, 4)?);
    if n == 0 || n > 200 || 12 + 16 * n > sfnt.len() {
        return Err(Refusal::Unreadable);
    }
    let mut tables = HashMap::new();
    for i in 0..n {
        let at = 12 + 16 * i;
        let tag = tag_at(sfnt, at)?;
        let offset = size(u32_at(sfnt, at + 8)?)?;
        let length = size(u32_at(sfnt, at + 12)?)?;
        if offset + length > sfnt.len() {
            return Err(Refusal::Unreadable);
        }
        tables.insert(tag, offset..offset + length);
    }
    Ok(tables)
}

pub(crate) fn tag_at(bytes: &[u8], at: usize) -> Result<[u8; 4], Refusal> {
    bytes
        .get(at..)
        .and_then(<[u8]>::first_chunk::<4>)
        .copied()
        .ok_or(Refusal::Unreadable)
}

pub(crate) fn u32_at(bytes: &[u8], at: usize) -> Result<u32, Refusal> {
    tag_at(bytes, at).map(u32::from_be_bytes)
}

pub(crate) fn u16_at(bytes: &[u8], at: usize) -> Result<u16, Refusal> {
    bytes
        .get(at..)
        .and_then(<[u8]>::first_chunk::<2>)
        .map(|b| u16::from_be_bytes(*b))
        .ok_or(Refusal::Unreadable)
}

pub(crate) fn size(n: u32) -> Result<usize, Refusal> {
    usize::try_from(n).map_err(|_| Refusal::Unreadable)
}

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
        out.extend(Wrap::<u16>::wrap(value).to_be_bytes());
    }
    let mut head = None;
    for ((tag, data), &at) in tables.iter_mut().zip(&offsets) {
        if tag == b"head" {
            head = Some((at, data.len()));
            if let Some(adjustment) = data.get_mut(8..12) {
                adjustment.fill(0);
            }
        }
        out.extend(tag);
        out.extend(checksum(data).to_be_bytes());
        out.extend(Wrap::<u32>::wrap(at).to_be_bytes());
        out.extend(Wrap::<u32>::wrap(data.len()).to_be_bytes());
    }
    for data in tables.values() {
        out.extend(data);
        out.resize((out.len() + 3) & !3, 0);
    }
    if let Some((at, len)) = head
        && len >= 12
    {
        let adjustment = 0xB1B0_AFBA_u32.wrapping_sub(checksum(&out));
        if let Some(field) = out.get_mut(at + 8..at + 12) {
            field.copy_from_slice(&adjustment.to_be_bytes());
        }
    }
    out
}

fn checksum(data: &[u8]) -> u32 {
    let (words, rest) = data.as_chunks::<4>();
    let sum = words
        .iter()
        .fold(0u32, |sum, word| sum.wrapping_add(u32::from_be_bytes(*word)));
    if rest.is_empty() {
        return sum;
    }
    let mut padded = [0u8; 4];
    padded.iter_mut().zip(rest).for_each(|(to, from)| *to = *from);
    sum.wrapping_add(u32::from_be_bytes(padded))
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
