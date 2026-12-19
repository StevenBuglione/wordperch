use std::collections::BTreeMap;

use flate2::{Decompress, FlushDecompress, Status};

use super::sfnt::{self, tag_at, u16_at, u32_at};
use super::{MAX_SFNT, Refusal};

pub(crate) fn decode(woff: &[u8]) -> Result<Vec<u8>, Refusal> {
    if woff.len() < 44 {
        return Err(Refusal::Unreadable);
    }
    let flavor = u32_at(woff, 4)?;
    let n = usize::from(u16_at(woff, 12)?);
    if &flavor.to_be_bytes() == b"ttcf" {
        return Err(Refusal::Collection);
    }
    if u64::from(u32_at(woff, 16)?) > MAX_SFNT {
        return Err(Refusal::TooLarge);
    }
    if n == 0 || 44 + 20 * n > woff.len() {
        return Err(Refusal::Unreadable);
    }
    let mut tables = BTreeMap::new();
    let mut total = 0u64;
    for i in 0..n {
        let at = 44 + 20 * i;
        let tag = tag_at(woff, at)?;
        let offset = u64::from(u32_at(woff, at + 4)?);
        let compressed = u64::from(u32_at(woff, at + 8)?);
        let length = u64::from(u32_at(woff, at + 12)?);
        total += length;
        let size = |n: u64| usize::try_from(n).map_err(|_| Refusal::Unreadable);
        if offset + compressed > u64::try_from(woff.len()).map_err(|_| Refusal::Unreadable)?
            || compressed > length
            || total > MAX_SFNT
        {
            return Err(Refusal::Unreadable);
        }
        let raw = woff
            .get(size(offset)?..size(offset + compressed)?)
            .ok_or(Refusal::Unreadable)?;
        let data = if compressed == length {
            raw.to_vec()
        } else {
            inflate(raw, size(length)?)?
        };
        tables.insert(tag, data);
    }
    Ok(sfnt::write(flavor, tables))
}

fn inflate(data: &[u8], length: usize) -> Result<Vec<u8>, Refusal> {
    let mut inflater = Decompress::new(true);
    let mut out = vec![0; length];
    let mut n = 0;
    let mut finished = false;
    while n < length && !finished {
        let (read, written) = (inflater.total_in(), inflater.total_out());
        let input = data
            .get(usize::try_from(read).map_err(|_| Refusal::Unreadable)?..)
            .ok_or(Refusal::Unreadable)?;
        let output = out.get_mut(n..).ok_or(Refusal::Unreadable)?;
        match inflater.decompress(input, output, FlushDecompress::None) {
            Ok(Status::StreamEnd) => finished = true,
            Ok(Status::Ok | Status::BufError) => {}
            Err(e) if e.needs_dictionary().is_some() => break,
            Err(_) => return Err(Refusal::Unreadable),
        }
        let got = usize::try_from(inflater.total_out() - written).map_err(|_| Refusal::Unreadable)?;
        if got == 0
            && (inflater.total_in() == read || usize::try_from(inflater.total_in()).unwrap_or(usize::MAX) >= data.len())
        {
            break;
        }
        n += got;
    }
    if n == length { Ok(out) } else { Err(Refusal::Unreadable) }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use flate2::{Compression, write::ZlibEncoder};

    use super::*;

    #[test]
    fn inflates_exactly_the_length_it_was_told() {
        let mut e = ZlibEncoder::new(Vec::new(), Compression::default());
        e.write_all(&[7; 100]).unwrap_or_default();
        let z = e.finish().unwrap_or_default();
        assert_eq!(inflate(&z, 100).map(|v| v.len()), Ok(100));
        assert_eq!(inflate(&z, 50).map(|v| v.len()), Ok(50));
        assert_eq!(inflate(&z, 101), Err(Refusal::Unreadable));
        assert_eq!(inflate(&z[..z.len() - 4], 100).map(|v| v.len()), Ok(100));
        assert_eq!(inflate(&[0x78, 0x9C, 0xFF], 10), Err(Refusal::Unreadable));
    }
}
