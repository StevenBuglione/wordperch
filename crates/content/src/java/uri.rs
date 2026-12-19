use super::chars::hex_digit;
use super::text::{decode_utf8, is_space_separator};
use wordperch_core::numeric::Wrap;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct UriError(pub &'static str);

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Uri {
    pub scheme: Option<String>,
    pub raw_authority: Option<String>,
    pub raw_path: Option<String>,
    pub raw_query: Option<String>,
    pub raw_fragment: Option<String>,
}

const DIGIT: &str = "0123456789";
const ALPHA: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const MARK: &str = "-_.!~*'()";
const RESERVED: &str = ";/?:@&=+$,[]";

#[derive(Clone, Copy)]
struct Class {
    chars: &'static [&'static str],
    escaped: bool,
}

const SCHEME_FIRST: Class = Class {
    chars: &[ALPHA],
    escaped: false,
};
const SCHEME: Class = Class {
    chars: &[ALPHA, DIGIT, "+-."],
    escaped: false,
};
const URIC: Class = Class {
    chars: &[RESERVED, ALPHA, DIGIT, MARK],
    escaped: true,
};
const PATH: Class = Class {
    chars: &[ALPHA, DIGIT, MARK, ":@&=+$,", ";/"],
    escaped: true,
};
const REG_NAME: Class = Class {
    chars: &[ALPHA, DIGIT, MARK, "$,;:@&=+"],
    escaped: true,
};

impl Class {
    fn allows(self, c: u16) -> bool {
        matches!(u8::try_from(c), Ok(b) if b != 0 && b < 128 && self.chars.iter().any(|set| set.as_bytes().contains(&b)))
    }
}

struct Parser<'a> {
    input: &'a [u16],
}

fn is_hex(c: u16) -> bool {
    u8::try_from(c).is_ok_and(|b| b < 128 && b.is_ascii_hexdigit())
}

fn is_iso_control(c: u16) -> bool {
    c <= 0x1F || (0x7F..=0x9F).contains(&c)
}

impl Parser<'_> {
    fn at(&self, p: usize, c: u8) -> bool {
        self.input.get(p) == Some(&u16::from(c))
    }

    fn scan_to(&self, start: usize, stop: &str) -> usize {
        let mut p = start;
        while let Some(&unit) = self.input.get(p)
            && !stop.encode_utf16().any(|s| s == unit)
        {
            p += 1;
        }
        p
    }

    fn hex_at(&self, p: usize) -> bool {
        self.input.get(p).is_some_and(|&u| is_hex(u))
    }

    fn class_width(&self, p: usize, end: usize, class: Class, c: u16) -> Result<Option<usize>, UriError> {
        if class.allows(c) {
            return Ok(Some(1));
        }
        if class.escaped && c == u16::from(b'%') {
            return if p + 3 <= end && self.hex_at(p + 1) && self.hex_at(p + 2) {
                Ok(Some(3))
            } else {
                Err(UriError("Malformed escape pair"))
            };
        }
        if class.escaped
            && c > 128
            && !char::from_u32(u32::from(c)).is_some_and(is_space_separator)
            && !is_iso_control(c)
        {
            return Ok(Some(1));
        }
        Ok(None)
    }

    fn scan_class(&self, start: usize, end: usize, class: Class) -> Result<usize, UriError> {
        let mut p = start;
        while p < end {
            let Some(&c) = self.input.get(p) else { break };
            let Some(width) = self.class_width(p, end, class, c)? else {
                break;
            };
            p += width;
        }
        Ok(p)
    }

    fn check(&self, start: usize, end: usize, class: Class, what: &'static str) -> Result<(), UriError> {
        if self.scan_class(start, end, class)? < end {
            Err(UriError(what))
        } else {
            Ok(())
        }
    }

    fn text(&self, start: usize, end: usize) -> String {
        String::from_utf16_lossy(self.input.get(start..end).unwrap_or_default())
    }

    fn hierarchical(&self, start: usize, uri: &mut Uri) -> Result<usize, UriError> {
        let n = self.input.len();
        let mut p = start;
        if self.at(p, b'/') && self.at(p + 1, b'/') {
            p += 2;
            let q = self.scan_to(p, "/?#");
            if q > p {
                self.check(p, q, REG_NAME, "Illegal character in authority")?;
                uri.raw_authority = Some(self.text(p, q));
                p = q;
            } else if q >= n {
                return Err(UriError("Expected authority"));
            }
        }
        let q = self.scan_to(p, "?#");
        self.check(p, q, PATH, "Illegal character in path")?;
        uri.raw_path = Some(self.text(p, q));
        p = q;
        if self.at(p, b'?') {
            p += 1;
            let q = self.scan_to(p, "#");
            self.check(p, q, URIC, "Illegal character in query")?;
            uri.raw_query = Some(self.text(p, q));
            p = q;
        }
        Ok(p)
    }

    fn scheme_end(&self) -> Option<usize> {
        for (p, &c) in self.input.iter().enumerate() {
            if "/?#".encode_utf16().any(|s| s == c) {
                return None;
            }
            if c == u16::from(b':') {
                return Some(p);
            }
        }
        None
    }

    fn scheme_specific(&self, p: usize, uri: &mut Uri) -> Result<usize, UriError> {
        if self.at(p, b'/') {
            return self.hierarchical(p, uri);
        }
        let q = self.scan_to(p, "#");
        if q <= p {
            return Err(UriError("Expected scheme-specific part"));
        }
        self.check(p, q, URIC, "Illegal character in opaque part")?;
        Ok(q)
    }

    fn parse(&self) -> Result<Uri, UriError> {
        let n = self.input.len();
        let mut uri = Uri::default();
        let mut p = if let Some(colon) = self.scheme_end() {
            if colon == 0 {
                return Err(UriError("Expected scheme name"));
            }
            self.check(0, 1, SCHEME_FIRST, "Illegal character in scheme name")?;
            self.check(1, colon, SCHEME, "Illegal character in scheme name")?;
            uri.scheme = Some(self.text(0, colon));
            self.scheme_specific(colon + 1, &mut uri)?
        } else {
            self.hierarchical(0, &mut uri)?
        };
        if self.at(p, b'#') {
            self.check(p + 1, n, URIC, "Illegal character in fragment")?;
            uri.raw_fragment = Some(self.text(p + 1, n));
            p = n;
        }
        if p < n {
            return Err(UriError("Expected end of URI"));
        }
        Ok(uri)
    }
}

impl Uri {
    pub fn parse(text: &str) -> Result<Self, UriError> {
        let input: Vec<u16> = text.encode_utf16().collect();
        Parser { input: &input }.parse()
    }

    pub fn path(&self) -> Option<String> {
        self.raw_path.as_deref().map(decode_escapes)
    }
}

fn decode_escapes(raw: &str) -> String {
    if !raw.contains('%') {
        return raw.to_owned();
    }
    let chars: Vec<char> = raw.chars().collect();
    let mut out = String::with_capacity(raw.len());
    let mut brackets = false;
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        if c == '[' {
            brackets = true;
        } else if brackets && c == ']' {
            brackets = false;
        }
        if c != '%' || brackets {
            out.push(c);
            i += 1;
            continue;
        }
        let hex = |c: char| c.to_digit(16).filter(|_| c.is_ascii());
        let mut bytes = Vec::new();
        while chars.get(i) == Some(&'%') {
            let (Some(high), Some(low)) = (
                chars.get(i + 1).and_then(|&c| hex(c)),
                chars.get(i + 2).and_then(|&c| hex(c)),
            ) else {
                break;
            };
            bytes.push((high * 16 + low).wrap());
            i += 3;
        }
        if bytes.is_empty() {
            out.push('%');
            i += 1;
            continue;
        }
        out.push_str(&decode_utf8(&bytes));
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("URLDecoder: {0}")]
pub struct UrlDecodeError(pub &'static str);

fn parse_hex_pair(first: u16, second: u16) -> Result<i32, UrlDecodeError> {
    let digit = |u: u16| hex_digit(u32::from(u)).ok_or(UrlDecodeError("Illegal hex characters in escape (%) pattern"));
    match first {
        0x2D => Ok(-Wrap::<i32>::wrap(digit(second)?)),
        0x2B => Ok(digit(second)?.wrap()),
        _ if first < u16::from(b'0') => Err(UrlDecodeError("Illegal hex characters in escape (%) pattern")),
        _ => Ok((digit(first)? * 16 + digit(second)?).wrap()),
    }
}

pub fn url_decode(text: &str) -> Result<String, UrlDecodeError> {
    let units: Vec<u16> = text.encode_utf16().collect();
    Ok(String::from_utf16_lossy(&url_decode_units(&units)?))
}

pub fn url_decode_units(units: &[u16]) -> Result<Vec<u16>, UrlDecodeError> {
    let mut out: Vec<u16> = Vec::with_capacity(units.len());
    let mut i = 0;
    while let Some(&unit) = units.get(i) {
        match unit {
            0x2B => {
                out.push(u16::from(b' '));
                i += 1;
            }
            0x25 => i = decode_escape_run(units, i, &mut out)?,
            unit => {
                out.push(unit);
                i += 1;
            }
        }
    }
    Ok(out)
}

fn decode_escape_run(units: &[u16], mut i: usize, out: &mut Vec<u16>) -> Result<usize, UrlDecodeError> {
    let mut bytes = Vec::new();
    while let [0x25, first, second, ..] = *units.get(i..).unwrap_or_default() {
        let value = parse_hex_pair(first, second)?;
        if value < 0 {
            return Err(UrlDecodeError(
                "Illegal hex characters in escape (%) pattern - negative value",
            ));
        }
        bytes.push(value.wrap());
        i += 3;
    }
    if units.get(i) == Some(&0x25) {
        return Err(UrlDecodeError("Incomplete trailing escape (%) pattern"));
    }
    out.extend(decode_utf8(&bytes).encode_utf16());
    Ok(i)
}
