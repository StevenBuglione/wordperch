use super::{XmlError, charsets, java_names, multibyte};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reader {
    Utf8,
    Utf16 { big_endian: bool },
    JavaUtf16 { big_endian: bool, bom: bool },
    JavaUtf8,
    JavaAscii,
    Multi(multibyte::Charset),
    Ucs4 { big_endian: bool },
    Ascii,
    Single(&'static charsets::Table),
}

pub(super) fn detect(bytes: &[u8]) -> Result<(Reader, usize, &'static str), XmlError> {
    let utf16 = |big_endian| Reader::Utf16 { big_endian };
    let ucs4 = |big_endian| Reader::Ucs4 { big_endian };
    let ebcdic = || XmlError::Encoding("CP037".into());
    Ok(match bytes {
        [0xFE, 0xFF, ..] => (utf16(true), 2, "UTF-16BE"),
        [0xFF, 0xFE, ..] => (utf16(false), 2, "UTF-16LE"),
        [0xEF, 0xBB, 0xBF, ..] => (Reader::Utf8, 3, "UTF-8"),
        [0x00, 0x00, 0x00, 0x3C, ..] => (ucs4(true), 0, "ISO-10646-UCS-4"),
        [0x3C, 0x00, 0x00, 0x00, ..] => (ucs4(false), 0, "ISO-10646-UCS-4"),
        [0x00, 0x00, 0x3C, 0x00, ..] | [0x00, 0x3C, 0x00, 0x00, ..] => {
            return Err(XmlError::Encoding("UCS-4 in an unusual byte order".into()));
        }
        [0x00, 0x3C, 0x00, 0x3F, ..] => (utf16(true), 0, "UTF-16BE"),
        [0x3C, 0x00, 0x3F, 0x00, ..] => (utf16(false), 0, "UTF-16LE"),
        [0x4C, 0x6F, 0xA7, 0x94, ..] => (
            Reader::Single(charsets::single_byte("CP037").ok_or_else(ebcdic)?),
            0,
            "CP037",
        ),
        _ => (Reader::Utf8, 0, "UTF-8"),
    })
}

pub(super) fn switch(current: Reader, detected: &str, declared: &str) -> Result<Reader, XmlError> {
    let upper = declared.to_ascii_uppercase();
    let unsupported = || Err(XmlError::Encoding(declared.to_owned()));
    if detected == declared {
        return Ok(current);
    }
    if matches!(current, Reader::Utf16 { .. }) && (upper == "UTF-16" || upper == "ISO-10646-UCS-2") {
        return Ok(current);
    }
    match upper.as_str() {
        "UTF-8" => return Ok(Reader::Utf8),
        "US-ASCII" => return Ok(Reader::Ascii),
        "ISO-10646-UCS-4" | "ISO-10646-UCS-2" => return unsupported(),
        _ => {}
    }
    let mut chars = declared.chars();
    let valid = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if !valid {
        return unsupported();
    }
    Ok(match upper.as_str() {
        "ISO-IR-6" | "ANSI_X3.4-1968" | "ANSI_X3.4-1986" | "ASCII" | "CSASCII" | "ISO646-US" | "US" | "IBM367"
        | "CP367" | "IBM-367" => Reader::Ascii,
        "UTF-16" | "UTF-16BE" => Reader::JavaUtf16 {
            big_endian: true,
            bom: true,
        },
        "UTF-16LE" => Reader::JavaUtf16 {
            big_endian: false,
            bom: true,
        },
        name => match charsets::single_byte(name) {
            Some(table) => Reader::Single(table),
            None => match java_reader(xerces_multi_byte(name).unwrap_or(declared)) {
                Some(reader) => reader,
                None => return unsupported(),
            },
        },
    })
}

fn xerces_multi_byte(name: &str) -> Option<&'static str> {
    Some(match name {
        "BIG5" | "CSBIG5" => "Big5",
        "EUC-JP" | "CSEUCPKDFMTJAPANESE" | "EXTENDED_UNIX_CODE_PACKED_FORMAT_FOR_JAPANESE" => "EUCJIS",
        "EUC-KR" | "CSEUCKR" => "KSC5601",
        "KS_C_5601-1987" | "ISO-IR-149" | "KS_C_5601-1989" | "KSC_5601" | "KOREAN" | "CSKSC56011987" => {
            "KS_C_5601-1987"
        }
        "GB2312" | "CSGB2312" => "GB2312",
        "ISO-2022-JP" | "CSISO2022JP" => "JIS",
        "ISO-2022-KR" | "CSISO2022KR" => "ISO2022KR",
        "ISO-2022-CN" => "ISO2022CN",
        "X0208" | "ISO-IR-87" | "CSISO87JISX0208" => "JIS0208",
        "X0212" | "ISO-IR-159" | "CSISO159JISX02121990" => "JIS0212",
        "GB18030" => "GB18030",
        "GBK" | "CP936" | "MS936" | "WINDOWS-936" => "GBK",
        "SHIFT_JIS" | "CSSHIFTJIS" | "MS_KANJI" => "SJIS",
        "WINDOWS-31J" | "CSWINDOWS31J" => "MS932",
        "IBM00924" | "CP00924" | "CCSID00924" | "EBCDIC-LATIN9--EURO" | "IBM-924" => "CP924",
        _ => return None,
    })
}

pub(super) fn java_reader(name: &str) -> Option<Reader> {
    let canonical = java_names::canonical(&name.to_ascii_uppercase())?;
    Some(match canonical {
        "UTF-8" => Reader::JavaUtf8,
        "US-ASCII" => Reader::JavaAscii,
        "UTF-16" => Reader::JavaUtf16 {
            big_endian: true,
            bom: true,
        },
        "x-UTF-16LE-BOM" => Reader::JavaUtf16 {
            big_endian: false,
            bom: true,
        },
        "UTF-16BE" => Reader::JavaUtf16 {
            big_endian: true,
            bom: false,
        },
        "UTF-16LE" => Reader::JavaUtf16 {
            big_endian: false,
            bom: false,
        },
        _ => match multibyte::Charset::java(canonical) {
            Some(charset) => Reader::Multi(charset),
            None => Reader::Single(
                charsets::single_byte(&canonical.to_ascii_uppercase())
                    .or_else(|| java_names::single_byte(canonical))?,
            ),
        },
    })
}
pub(super) fn read(reader: Reader, bytes: &[u8]) -> Result<String, XmlError> {
    match reader {
        Reader::Utf8 => xerces_utf8(bytes),
        Reader::Ascii if bytes.is_ascii() => Ok(bytes.iter().map(|&b| char::from(b)).collect()),
        Reader::Ascii => Err(XmlError::Malformed("US-ASCII")),
        Reader::Single(table) => Ok(table.decode(bytes)),
        Reader::Utf16 { big_endian } => {
            if !bytes.len().is_multiple_of(2) {
                return Err(XmlError::Malformed("UTF-16"));
            }
            let units = bytes.as_chunks::<2>().0.iter().map(|&b| unit16(b, big_endian));
            char::decode_utf16(units)
                .collect::<Result<String, _>>()
                .map_err(|_| XmlError::Malformed("UTF-16"))
        }
        Reader::JavaUtf16 { big_endian, bom } => Ok(java_utf16(bytes, big_endian, bom)),
        Reader::JavaUtf8 => Ok(crate::java::text::decode_utf8(bytes)),
        Reader::JavaAscii => Ok(bytes
            .iter()
            .map(|&b| if b.is_ascii() { char::from(b) } else { '\u{FFFD}' })
            .collect()),
        Reader::Multi(charset) => Ok(multibyte::decode(charset, bytes)),
        Reader::Ucs4 { big_endian } => {
            if !bytes.len().is_multiple_of(4) {
                return Err(XmlError::Malformed("UCS-4"));
            }
            let units = bytes.as_chunks::<4>().0.iter().map(|b| {
                if big_endian {
                    u16::from_be_bytes([b[2], b[3]])
                } else {
                    u16::from_le_bytes([b[0], b[1]])
                }
            });
            char::decode_utf16(units)
                .collect::<Result<String, _>>()
                .map_err(|_| XmlError::Malformed("UCS-4"))
        }
    }
}

fn unit16(b: [u8; 2], big_endian: bool) -> u16 {
    if big_endian {
        u16::from_be_bytes(b)
    } else {
        u16::from_le_bytes(b)
    }
}

fn unit16_at(bytes: &[u8], at: usize, big_endian: bool) -> Option<u16> {
    bytes.get(at..)?.first_chunk::<2>().map(|&b| unit16(b, big_endian))
}

fn java_utf16(bytes: &[u8], default_big_endian: bool, bom: bool) -> String {
    let mut big_endian = default_big_endian;
    let mut i = 0;
    match bytes {
        [0xFE, 0xFF, ..] if bom => (big_endian, i) = (true, 2),
        [0xFF, 0xFE, ..] if bom => (big_endian, i) = (false, 2),
        _ => {}
    }
    let mut units: Vec<u16> = Vec::with_capacity(bytes.len() / 2);
    while let Some(c) = unit16_at(bytes, i, big_endian) {
        if (0xD800..0xDC00).contains(&c) {
            let Some(c2) = unit16_at(bytes, i + 2, big_endian) else {
                units.push(0xFFFD);
                i = bytes.len();
                break;
            };
            if (0xDC00..0xE000).contains(&c2) {
                units.extend([c, c2]);
            } else {
                units.push(0xFFFD);
            }
            i += 4;
        } else if (0xDC00..0xE000).contains(&c) {
            units.push(0xFFFD);
            i += 2;
        } else {
            units.push(c);
            i += 2;
        }
    }
    if i < bytes.len() {
        units.push(0xFFFD);
    }
    String::from_utf16_lossy(&units)
}

fn xerces_utf8(bytes: &[u8]) -> Result<String, XmlError> {
    let bad = || XmlError::Malformed("UTF-8");
    let byte = |at: usize| bytes.get(at).copied().ok_or_else(bad);
    let continuation = |b: u8| b & 0xC0 == 0x80;
    let mut out = String::with_capacity(bytes.len());
    let mut i = 0;
    while let Some(&b0) = bytes.get(i) {
        let (c, used) = if b0 < 0x80 {
            (u32::from(b0), 1)
        } else if b0 & 0xE0 == 0xC0 && b0 & 0x1E != 0 {
            let b1 = byte(i + 1)?;
            if !continuation(b1) {
                return Err(bad());
            }
            ((u32::from(b0) << 6 & 0x7C0) | u32::from(b1 & 0x3F), 2)
        } else if b0 & 0xF0 == 0xE0 {
            let b1 = byte(i + 1)?;
            if !continuation(b1) || (b0 == 0xED && b1 >= 0xA0) || (b0 == 0xE0 && b1 < 0xA0) {
                return Err(bad());
            }
            let b2 = byte(i + 2)?;
            if !continuation(b2) {
                return Err(bad());
            }
            (
                (u32::from(b0 & 0x0F) << 12) | (u32::from(b1 & 0x3F) << 6) | u32::from(b2 & 0x3F),
                3,
            )
        } else if b0 & 0xF8 == 0xF0 {
            let b1 = byte(i + 1)?;
            if !continuation(b1) || (b0 == 0xF0 && b1 < 0x90) {
                return Err(bad());
            }
            let (b2, b3) = (byte(i + 2)?, byte(i + 3)?);
            if !continuation(b2) || !continuation(b3) {
                return Err(bad());
            }
            let c = (u32::from(b0 & 0x07) << 18)
                | (u32::from(b1 & 0x3F) << 12)
                | (u32::from(b2 & 0x3F) << 6)
                | u32::from(b3 & 0x3F);
            (c, 4)
        } else {
            return Err(bad());
        };
        out.push(char::from_u32(c).ok_or_else(bad)?);
        i += used;
    }
    Ok(out)
}
