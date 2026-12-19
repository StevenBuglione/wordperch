use std::collections::{BTreeMap, HashMap, HashSet};

use brotli_decompressor::{BrotliDecompressStream, BrotliResult, BrotliState, StandardAlloc};

use super::reader::Reader;
use super::{MAX_SFNT, Refusal, glyf, sfnt};

const KNOWN: [&[u8; 4]; 63] = [
    b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name", b"OS/2", b"post", b"cvt ", b"fpgm", b"glyf", b"loca",
    b"prep", b"CFF ", b"VORG", b"EBDT", b"EBLC", b"gasp", b"hdmx", b"kern", b"LTSH", b"PCLT", b"VDMX", b"vhea",
    b"vmtx", b"BASE", b"GDEF", b"GPOS", b"GSUB", b"EBSC", b"JSTF", b"MATH", b"CBDT", b"CBLC", b"COLR", b"CPAL",
    b"SVG ", b"sbix", b"acnt", b"avar", b"bdat", b"bloc", b"bsln", b"cvar", b"fdsc", b"feat", b"fmtx", b"fvar",
    b"gvar", b"hsty", b"just", b"lcar", b"mort", b"morx", b"opbd", b"prop", b"trak", b"Zapf", b"Silf", b"Glat",
    b"Gloc", b"Feat", b"Sill",
];

#[derive(Debug)]
struct Entry {
    tag: [u8; 4],
    transformed: bool,
    length: u64,
}

pub(crate) fn decode(woff2: &[u8]) -> Result<Vec<u8>, Refusal> {
    let mut r = Reader::new(woff2);
    r.skip(4)?;
    let flavor = u32::try_from(r.u32()?).map_err(|_| Refusal::Unreadable)?;
    if flavor == 0x7474_6366 {
        return Err(Refusal::Collection);
    }
    r.skip(4)?;
    let n = usize::try_from(r.u16()?).map_err(|_| Refusal::Unreadable)?;
    r.skip(2)?;
    r.skip(4)?;
    let compressed = r.u32()?;
    r.skip(4 + 12 + 8)?;
    if n == 0 || n > 200 {
        return Err(Refusal::Unreadable);
    }
    let entries = entries(&mut r, n)?;
    let total: u64 = entries.iter().map(|e| e.length).sum();
    if total > MAX_SFNT {
        return Err(Refusal::TooLarge);
    }
    if compressed > u64::try_from(r.left()).map_err(|_| Refusal::Unreadable)? {
        return Err(Refusal::Unreadable);
    }
    let data = unbrotli(r.bytes(size(compressed)?)?, size(total)?)?;
    let mut raw = HashMap::new();
    let mut at = 0;
    for e in &entries {
        let length = size(e.length)?;
        let table = data.get(at..at + length).ok_or(Refusal::Unreadable)?;
        raw.insert(e.tag, table.to_vec());
        at += length;
    }
    tables(&entries, raw).map(|tables| sfnt::write(flavor, tables))
}

fn size(n: u64) -> Result<usize, Refusal> {
    usize::try_from(n).map_err(|_| Refusal::Unreadable)
}

fn entries(r: &mut Reader<'_>, n: usize) -> Result<Vec<Entry>, Refusal> {
    let mut entries = Vec::with_capacity(n);
    for _ in 0..n {
        let flags = r.u8()?;
        let tag = match usize::try_from(flags & 0x3F).map_err(|_| Refusal::Unreadable)? {
            63 => *r.array::<4>()?,
            known => **KNOWN.get(known).ok_or(Refusal::Unreadable)?,
        };
        let version = flags >> 6;
        let orig = r.base128()?;
        let glyph_table = &tag == b"glyf" || &tag == b"loca";
        let transformed = if glyph_table { version == 0 } else { version != 0 };
        let length = if transformed { r.base128()? } else { orig };
        if orig > MAX_SFNT || length > MAX_SFNT {
            return Err(Refusal::TooLarge);
        }
        entries.push(Entry {
            tag,
            transformed,
            length,
        });
    }
    if entries.iter().map(|e| e.tag).collect::<HashSet<_>>().len() != n {
        return Err(Refusal::Unreadable);
    }
    let find = |tag: &[u8; 4]| entries.iter().find(|e| &e.tag == tag);
    match (find(b"glyf"), find(b"loca")) {
        (Some(g), Some(l)) if g.transformed != l.transformed => return Err(Refusal::Unreadable),
        (Some(_), None) | (None, Some(_)) => return Err(Refusal::Unreadable),
        _ => {}
    }
    if entries
        .iter()
        .any(|e| e.transformed && !matches!(&e.tag, b"glyf" | b"loca" | b"hmtx"))
    {
        return Err(Refusal::Unreadable);
    }
    Ok(entries)
}

fn tables(entries: &[Entry], mut raw: HashMap<[u8; 4], Vec<u8>>) -> Result<BTreeMap<[u8; 4], Vec<u8>>, Refusal> {
    let mut tables = BTreeMap::new();
    let mut x_mins = None;
    if entries.iter().any(|e| &e.tag == b"glyf" && e.transformed) {
        let g = glyf::rebuild(raw.get(b"glyf").map_or(&[][..], Vec::as_slice))?;
        if g.forced_long
            && let Some(head) = raw.get_mut(b"head")
            && let Some(format) = head.get_mut(50..52)
        {
            format.copy_from_slice(&[0, 1]);
        }
        tables.insert(*b"glyf", g.glyf);
        tables.insert(*b"loca", g.loca);
        x_mins = Some(g.x_mins);
    }
    for e in entries {
        if !e.transformed {
            tables.insert(e.tag, raw.remove(&e.tag).unwrap_or_default());
        }
    }
    if entries.iter().any(|e| &e.tag == b"hmtx" && e.transformed) {
        let x_mins = x_mins.ok_or(Refusal::Unreadable)?;
        let data = raw.get(b"hmtx").map_or(&[][..], Vec::as_slice);
        let hmtx = hmtx(data, tables.get(b"hhea"), tables.get(b"maxp"), &x_mins)?;
        tables.insert(*b"hmtx", hmtx);
    }
    Ok(tables)
}

fn hmtx(data: &[u8], hhea: Option<&Vec<u8>>, maxp: Option<&Vec<u8>>, x_mins: &[i32]) -> Result<Vec<u8>, Refusal> {
    let (Some(hhea), Some(maxp)) = (hhea.filter(|h| h.len() >= 36), maxp.filter(|m| m.len() >= 6)) else {
        return Err(Refusal::Unreadable);
    };
    let metrics = usize::from(sfnt::u16_at(hhea, 34)?);
    let glyphs = usize::from(sfnt::u16_at(maxp, 4)?);
    if metrics < 1 || metrics > glyphs || glyphs > x_mins.len() {
        return Err(Refusal::Unreadable);
    }
    let mut r = Reader::new(data);
    let flags = r.u8()?;
    let advances = (0..metrics).map(|_| r.u16()).collect::<Result<Vec<_>, _>>()?;
    let mut lsbs = Vec::with_capacity(glyphs);
    for (i, &x_min) in x_mins.iter().enumerate().take(glyphs) {
        let omitted = if i < metrics { flags & 1 != 0 } else { flags & 2 != 0 };
        lsbs.push(if omitted { x_min } else { r.s16()? });
    }
    let mut out = Vec::with_capacity(metrics * 4 + (glyphs - metrics) * 2);
    for (i, lsb) in lsbs.into_iter().enumerate() {
        if let Some(advance) = advances.get(i) {
            out.extend(&advance.to_be_bytes()[2..]);
        }
        out.extend(&lsb.to_be_bytes()[2..]);
    }
    Ok(out)
}

fn unbrotli(data: &[u8], expected: usize) -> Result<Vec<u8>, Refusal> {
    let mut state = BrotliState::new(
        StandardAlloc::default(),
        StandardAlloc::default(),
        StandardAlloc::default(),
    );
    let mut out = vec![0; expected + 1];
    let (mut available_in, mut input_offset) = (data.len(), 0);
    let (mut available_out, mut output_offset, mut written) = (out.len(), 0, 0);
    let result = BrotliDecompressStream(
        &mut available_in,
        &mut input_offset,
        data,
        &mut available_out,
        &mut output_offset,
        &mut out,
        &mut written,
        &mut state,
    );
    if !matches!(result, BrotliResult::ResultSuccess) || output_offset != expected {
        return Err(Refusal::Unreadable);
    }
    if input_offset < data.len() && tail_noticed(data.len(), input_offset) {
        return Err(Refusal::Unreadable);
    }
    out.truncate(expected);
    Ok(out)
}

const fn tail_noticed(len: usize, used: usize) -> bool {
    let mut base = 0;
    loop {
        if len < base + 4096 {
            return true;
        }
        if used < base + 4064 {
            return false;
        }
        base += 4064;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stored(bytes: &[u8]) -> Vec<u8> {
        let mlen = bytes.len() - 1;
        let mut bits: u64 = 0;
        let mut n = 0;
        let mut put = |value: u64, width: u32| {
            bits |= value << n;
            n += width;
        };
        put(0, 1);
        put(0, 1);
        put(0, 2);
        put(u64::try_from(mlen).unwrap(), 16);
        put(1, 1);
        let mut out = bits.to_le_bytes()[..usize::try_from(n).unwrap().div_ceil(8)].to_vec();
        out.extend(bytes);
        out.push(0b11);
        out
    }

    #[test]
    fn unpacks_exactly_and_refuses_what_java_refuses() {
        let s = stored(b"hello");
        assert_eq!(unbrotli(&s, 5).as_deref(), Ok(&b"hello"[..]));
        assert_eq!(unbrotli(&s, 4), Err(Refusal::Unreadable));
        assert_eq!(unbrotli(&s, 6), Err(Refusal::Unreadable));
        let mut tail = s.clone();
        tail.push(0);
        assert_eq!(unbrotli(&tail, 5), Err(Refusal::Unreadable));
        assert!(tail_noticed(100, 50));
        assert!(!tail_noticed(9000, 100));
        assert!(tail_noticed(9000, 8200));
    }
}
