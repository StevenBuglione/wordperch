use super::XmlError;
use super::reader::{Reader, read};

pub(super) fn read_declaration(body: &[u8], reader: Reader) -> Result<Option<(String, usize)>, XmlError> {
    let width = match reader {
        Reader::Utf16 { .. } => 2,
        Reader::Ucs4 { .. } => 4,
        Reader::Utf8
        | Reader::JavaUtf16 { .. }
        | Reader::JavaUtf8
        | Reader::JavaAscii
        | Reader::Multi(_)
        | Reader::Ascii
        | Reader::Single(_) => 1,
    };
    let unit = |at: usize| -> Option<u32> {
        let b = body.get(at * width..at * width + width)?;
        let &[first, ..] = b else {
            return None;
        };
        Some(match reader {
            Reader::Utf16 { big_endian: true } | Reader::Ucs4 { big_endian: true } => {
                b.iter().fold(0, |v, &x| v << 8 | u32::from(x))
            }
            Reader::Utf16 { .. } | Reader::Ucs4 { .. } => b.iter().rev().fold(0, |v, &x| v << 8 | u32::from(x)),
            Reader::Single(table) => u32::from(table.char(first)),
            Reader::Utf8
            | Reader::JavaUtf16 { .. }
            | Reader::JavaUtf8
            | Reader::JavaAscii
            | Reader::Multi(_)
            | Reader::Ascii => u32::from(first),
        })
    };
    let starts = "<?xml".chars().enumerate().all(|(i, c)| unit(i) == Some(u32::from(c)));
    if !starts || !matches!(unit(5), Some(0x20 | 0x9 | 0xA | 0xD)) {
        return Ok(None);
    }
    let mut at = 6;
    while let Some(u) = unit(at) {
        if u == u32::from(b'?') && unit(at + 1) == Some(u32::from(b'>')) {
            let end = (at + 2) * width;
            let declaration = body.get(..end).ok_or(XmlError::Declaration("unterminated"))?;
            return Ok(Some((read(reader, declaration)?, end)));
        }
        at += 1;
    }
    Err(XmlError::Declaration("unterminated"))
}

pub(super) struct Declaration {
    pub(super) version: String,
    pub(super) encoding: Option<String>,
}

const XML_SPACE: [char; 4] = [' ', '\t', '\r', '\n'];

impl Declaration {
    pub(super) fn parse(text: &str) -> Result<Self, XmlError> {
        let inner = text
            .strip_prefix("<?xml")
            .and_then(|t| t.strip_suffix("?>"))
            .ok_or(XmlError::Declaration("form"))?;
        let fields = Self::fields(inner)?;
        let names: Vec<&str> = fields.iter().map(|(n, _)| *n).collect();
        let order_ok = matches!(
            names.as_slice(),
            ["version"] | ["version", "encoding" | "standalone"] | ["version", "encoding", "standalone"]
        );
        if !order_ok {
            return Err(XmlError::Declaration("pseudo-attributes"));
        }
        let Some(&(_, version)) = fields.first() else {
            return Err(XmlError::Declaration("pseudo-attributes"));
        };
        if version != "1.0" && version != "1.1" {
            return Err(XmlError::Declaration("version"));
        }
        if let Some((_, standalone)) = fields.iter().find(|(n, _)| *n == "standalone")
            && *standalone != "yes"
            && *standalone != "no"
        {
            return Err(XmlError::Declaration("standalone"));
        }
        Ok(Self {
            version: version.to_owned(),
            encoding: fields
                .iter()
                .find(|(n, _)| *n == "encoding")
                .map(|(_, v)| (*v).to_owned()),
        })
    }

    fn fields(inner: &str) -> Result<Vec<(&str, &str)>, XmlError> {
        let mut rest = inner;
        let mut fields = Vec::new();
        loop {
            let trimmed = rest.trim_start_matches(XML_SPACE);
            if trimmed.is_empty() {
                return Ok(fields);
            }
            if trimmed.len() == rest.len() {
                return Err(XmlError::Declaration("space required"));
            }
            let (name, after) = trimmed
                .split_once('=')
                .ok_or(XmlError::Declaration("pseudo-attribute"))?;
            let after = after.trim_start_matches(XML_SPACE);
            let quote = after
                .chars()
                .next()
                .filter(|q| matches!(q, '"' | '\''))
                .ok_or(XmlError::Declaration("quote"))?;
            let end = after[1..].find(quote).ok_or(XmlError::Declaration("quote"))? + 1;
            fields.push((name.trim_end_matches(XML_SPACE), &after[1..end]));
            rest = &after[end + 1..];
        }
    }
}
