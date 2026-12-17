//! `FontBox`'s `NamingTable`: every name record, decoded with the charset `FontBox` picks for its platform, in a
//! lookup where the last record of a key wins (even one whose string was out of range and so is null).

use std::collections::HashMap;

use super::Entry;
use super::stream::{Read, Stream};
use crate::java::text::decode_latin1;

type Key = (u32, u32, u32, u32);

/// The names, by (name ID, platform, encoding, language), still undecoded: a font may hold thousands, and only two
/// are ever read.
#[derive(Debug, Default)]
pub(crate) struct Names<'a>(HashMap<Key, Option<&'a [u8]>>);

impl Names<'_> {
    /// `getName`.
    pub(crate) fn get(&self, name: u32, platform: u32, encoding: u32, language: u32) -> Option<String> {
        let bytes = (*self.0.get(&(name, platform, encoding, language))?)?;
        Some(decode(bytes, platform, encoding))
    }

    /// `getEnglishName`: Unicode (encodings 4 to 0), then Windows US English, then Macintosh Roman.
    pub(crate) fn english(&self, name: u32) -> Option<String> {
        (0..=4)
            .rev()
            .find_map(|encoding| self.get(name, 0, encoding, 0))
            .or_else(|| self.get(name, 3, 1, 1033))
            .or_else(|| self.get(name, 1, 0, 0))
    }
}

pub(crate) fn read<'a>(s: &mut Stream<'a>, table: Entry) -> Read<Names<'a>> {
    s.u16()?;
    let count = s.u16()?;
    s.u16()?;
    let mut records = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let r = [s.u16()?, s.u16()?, s.u16()?, s.u16()?, s.u16()?, s.u16()?];
        records.push(r);
    }
    let mut names = Names::default();
    for [platform, encoding, language, name, length, offset] in records {
        // The strings are found from the record count, whatever the table's storage offset says.
        let text = if u64::from(offset) > table.length {
            None
        } else {
            let at = table.offset + 6 + u64::from(count) * 12 + u64::from(offset);
            s.seek(i64::try_from(at).unwrap_or(i64::MAX))?;
            Some(s.bytes(i64::from(length))?)
        };
        names.0.insert((name, platform, encoding, language), text);
    }
    Ok(names)
}

/// `NamingTable.getCharset`.
fn decode(bytes: &[u8], platform: u32, encoding: u32) -> String {
    match (platform, encoding) {
        (3, 0 | 1) | (0, _) => utf16(bytes, true),
        (2, 0) => bytes
            .iter()
            .map(|&b| if b < 0x80 { char::from(b) } else { '\u{FFFD}' })
            .collect(),
        (2, 1) => utf16(bytes, false),
        _ => decode_latin1(bytes),
    }
}

/// `String(bytes, UTF_16)` (`bom`: a leading byte-order mark picks the order, big-endian otherwise) or
/// `UTF_16BE`, with the JDK's replacements: a reversed mark or a lone low surrogate is one U+FFFD, a high
/// surrogate not followed by a low one is one U+FFFD for both units, and whatever is left at the end is one more.
fn utf16(bytes: &[u8], bom: bool) -> String {
    let mut units = Vec::with_capacity(bytes.len() / 2);
    let mut big = true;
    let mut decided = !bom;
    let mut i = 0;
    let unit = |big: bool, i: usize| {
        let (a, b) = (u16::from(bytes[i]), u16::from(bytes[i + 1]));
        if big { (a << 8) | b } else { (b << 8) | a }
    };
    while bytes.len() - i > 1 {
        if !decided {
            decided = true;
            match unit(true, i) {
                0xFEFF | 0xFFFE => {
                    big = unit(true, i) == 0xFEFF;
                    i += 2;
                    continue;
                }
                _ => {}
            }
        }
        let c = unit(big, i);
        match c {
            0xFFFE | 0xDC00..=0xDFFF => {
                units.push(0xFFFD);
                i += 2;
            }
            0xD800..=0xDBFF => {
                if bytes.len() - (i + 2) < 2 {
                    break;
                }
                let low = unit(big, i + 2);
                if (0xDC00..=0xDFFF).contains(&low) {
                    units.extend([c, low]);
                } else {
                    units.push(0xFFFD);
                }
                i += 4;
            }
            _ => {
                units.push(c);
                i += 2;
            }
        }
    }
    if i < bytes.len() {
        units.push(0xFFFD);
    }
    String::from_utf16_lossy(&units)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_utf16_as_the_jdk_does() {
        assert_eq!(utf16(&[0xFF, 0xFE, b'A', 0], true), "A");
        assert_eq!(utf16(&[0xFE, 0xFF, 0, b'A'], true), "A");
        assert_eq!(utf16(&[0, b'A', 0xFE, 0xFF], true), "A\u{FEFF}");
        assert_eq!(utf16(&[0, b'A', 0xFF, 0xFE], true), "A\u{FFFD}");
        assert_eq!(utf16(&[0xFE, 0xFF], false), "\u{FEFF}");
        assert_eq!(utf16(&[0, b'A', 0], true), "A\u{FFFD}");
        assert_eq!(utf16(&[0xD8, 0x00, 0, b'A', 0, b'B'], true), "\u{FFFD}B");
        assert_eq!(utf16(&[0xD8, 0x00, 0xDC], true), "\u{FFFD}");
        assert_eq!(utf16(&[0xD8, 0x3D, 0xDE, 0x00], true), "\u{1F600}");
        assert_eq!(utf16(&[0xDC, 0x00, 0, b'A'], true), "\u{FFFD}A");
        assert_eq!(decode(&[b'A', 0xC9], 2, 0), "A\u{FFFD}");
        assert_eq!(decode(&[b'A', 0xC9], 1, 0), "A\u{C9}");
    }
}
