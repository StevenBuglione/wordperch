//! The parts of `java.net.URI` and `java.net.URLDecoder` that book hrefs go through.
//!
//! [`Uri::parse`] follows `URI.Parser` (RFC 2396 with Java's deviations: an empty path and an empty authority
//! before a path are allowed, and a non-ASCII character that is neither a space nor a control counts as a legal
//! "other" character). An authority is kept as a registry name; an IPv6 literal (`[...]`) is refused rather than
//! parsed, which never matters for an EPUB href because `[` and `]` are escaped before it is parsed.
//! [`Uri::path`] is `getPath()`: percent-escapes decoded as UTF-8 with replacement. [`url_decode`] is
//! `URLDecoder.decode(s, UTF_8)`, `+` included.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "the format's integer arithmetic: its narrowing casts wrap and truncate exactly as `as` does"
)]

use super::chars::hex_digit;
use super::text::{decode_utf8, is_space_separator};

/// Why a string is not a URI (`URISyntaxException`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct UriError(pub &'static str);

/// A parsed URI's raw components; `None` where the URI has no such component.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Uri {
    pub scheme: Option<String>,
    pub raw_authority: Option<String>,
    /// The raw path; [`Uri::path`] decodes it. An opaque URI (`mailto:x`) has none.
    pub raw_path: Option<String>,
    pub raw_query: Option<String>,
    pub raw_fragment: Option<String>,
}

const DIGIT: &str = "0123456789";
const ALPHA: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const MARK: &str = "-_.!~*'()";
const RESERVED: &str = ";/?:@&=+$,[]";

/// Which characters a component allows, and whether escapes and "other" characters are allowed too.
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
        c != 0 && c < 128 && self.chars.iter().any(|set| set.as_bytes().contains(&(c as u8)))
    }
}

struct Parser<'a> {
    input: &'a [u16],
}

fn is_hex(c: u16) -> bool {
    c < 128 && (c as u8).is_ascii_hexdigit()
}

fn is_iso_control(c: u16) -> bool {
    c <= 0x1F || (0x7F..=0x9F).contains(&c)
}

impl Parser<'_> {
    fn at(&self, p: usize, c: u8) -> bool {
        self.input.get(p) == Some(&u16::from(c))
    }

    /// The first index from `start` holding one of `stop`, or the end.
    fn scan_to(&self, start: usize, stop: &str) -> usize {
        let mut p = start;
        while p < self.input.len() && !stop.encode_utf16().any(|s| s == self.input[p]) {
            p += 1;
        }
        p
    }

    /// The end of the run from `start` that `class` allows (with escapes when it allows them).
    fn scan_class(&self, start: usize, end: usize, class: Class) -> Result<usize, UriError> {
        let mut p = start;
        while p < end {
            let c = self.input[p];
            if class.allows(c) {
                p += 1;
            } else if class.escaped && c == u16::from(b'%') {
                if p + 3 <= end && is_hex(self.input[p + 1]) && is_hex(self.input[p + 2]) {
                    p += 3;
                } else {
                    return Err(UriError("Malformed escape pair"));
                }
            } else if class.escaped
                && c > 128
                && !char::from_u32(u32::from(c)).is_some_and(is_space_separator)
                && !is_iso_control(c)
            {
                p += 1;
            } else {
                break;
            }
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
        String::from_utf16_lossy(&self.input[start..end])
    }

    fn hierarchical(&self, start: usize, uri: &mut Uri) -> Result<usize, UriError> {
        let n = self.input.len();
        let mut p = start;
        if self.at(p, b'/') && self.at(p + 1, b'/') {
            p += 2;
            let q = self.scan_to(p, "/?#");
            if q > p {
                // Every character a registry name allows, else not an authority this port accepts.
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

    /// `Parser.scan(0, n, "/?#", ":")`: the index of a `:` that comes before any `/`, `?` or `#`.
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
            let p = colon + 1;
            if self.at(p, b'/') {
                self.hierarchical(p, &mut uri)?
            } else {
                let q = self.scan_to(p, "#");
                if q <= p {
                    return Err(UriError("Expected scheme-specific part"));
                }
                self.check(p, q, URIC, "Illegal character in opaque part")?;
                q
            }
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
    /// `new URI(text)`.
    pub fn parse(text: &str) -> Result<Self, UriError> {
        let input: Vec<u16> = text.encode_utf16().collect();
        Parser { input: &input }.parse()
    }

    /// `getPath()`: the path with its escapes decoded.
    pub fn path(&self) -> Option<String> {
        self.raw_path.as_deref().map(decode_escapes)
    }
}

/// `URI.decode(s, true)`: runs of `%XX` decoded together as UTF-8 with replacement; a `%` inside `[...]` is kept.
fn decode_escapes(raw: &str) -> String {
    if !raw.contains('%') {
        return raw.to_owned();
    }
    let chars: Vec<char> = raw.chars().collect();
    let mut out = String::with_capacity(raw.len());
    let mut brackets = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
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
            bytes.push((high * 16 + low) as u8);
            i += 3;
        }
        if bytes.is_empty() {
            // Not an escape (parsing refuses one, so only a hand-made Uri gets here): kept as it is.
            out.push('%');
            i += 1;
            continue;
        }
        out.push_str(&decode_utf8(&bytes));
    }
    out
}

/// Why `URLDecoder.decode` refused a string (`IllegalArgumentException`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("URLDecoder: {0}")]
pub struct UrlDecodeError(pub &'static str);

/// `Integer.parseInt(s, i, i + 2, 16)` on two UTF-16 units: an optional sign, then digits of any script.
fn parse_hex_pair(first: u16, second: u16) -> Result<i32, UrlDecodeError> {
    let digit = |u: u16| hex_digit(u32::from(u)).ok_or(UrlDecodeError("Illegal hex characters in escape (%) pattern"));
    match first {
        0x2D => Ok(-(digit(second)? as i32)),
        0x2B => Ok(digit(second)? as i32),
        _ if first < u16::from(b'0') => Err(UrlDecodeError("Illegal hex characters in escape (%) pattern")),
        _ => Ok((digit(first)? * 16 + digit(second)?) as i32),
    }
}

/// `URLDecoder.decode(text, UTF_8)`.
pub fn url_decode(text: &str) -> Result<String, UrlDecodeError> {
    let units: Vec<u16> = text.encode_utf16().collect();
    Ok(String::from_utf16_lossy(&url_decode_units(&units)?))
}

/// [`url_decode`] on UTF-16 units, as Java holds strings: a lone surrogate passes through unchanged.
pub fn url_decode_units(units: &[u16]) -> Result<Vec<u16>, UrlDecodeError> {
    let n = units.len();
    let mut out: Vec<u16> = Vec::with_capacity(n);
    let mut i = 0;
    while i < n {
        match units[i] {
            0x2B => {
                out.push(u16::from(b' '));
                i += 1;
            }
            0x25 => {
                let mut bytes = Vec::new();
                while i + 2 < n && units[i] == 0x25 {
                    let value = parse_hex_pair(units[i + 1], units[i + 2])?;
                    if value < 0 {
                        return Err(UrlDecodeError(
                            "Illegal hex characters in escape (%) pattern - negative value",
                        ));
                    }
                    bytes.push(value as u8);
                    i += 3;
                }
                if i < n && units[i] == 0x25 {
                    return Err(UrlDecodeError("Incomplete trailing escape (%) pattern"));
                }
                out.extend(decode_utf8(&bytes).encode_utf16());
            }
            unit => {
                out.push(unit);
                i += 1;
            }
        }
    }
    Ok(out)
}
