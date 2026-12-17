//! Text decoding and whitespace as the JVM does them.
//!
//! - [`decode_utf8`] is `String(bytes, UTF_8)`, Kotlin's `decodeToString()` and the UTF-8 `CharsetDecoder` with
//!   `REPLACE`: one U+FFFD per malformed sequence as the JDK measures it, which is not always one per byte the way
//!   [`String::from_utf8_lossy`] counts (an encoded surrogate `ED A0 80` is one U+FFFD, not three). Strict decoding
//!   (`decodeToString(throwOnInvalidSequence = true)`) accepts exactly what [`std::str::from_utf8`] accepts.
//! - [`decode_latin1`] is ISO-8859-1, which the WHATWG encodings Rust crates use map to windows-1252 instead.
//! - [`is_regex_space`] is a Java regex `\s` (ASCII only); [`is_regex_z_or_space`] is `[\p{Z}\s]`, with the space
//!   separators of Unicode 13, which JDK 17 uses.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "a port of JVM arithmetic: Java's narrowing casts wrap and truncate exactly as `as` does"
)]

/// Java's lenient UTF-8 decoding.
pub fn decode_utf8(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let (decoded, used) = next_utf8(&bytes[i..]);
        out.push(decoded.unwrap_or('\u{FFFD}'));
        i += used;
    }
    out
}

const fn continuation(b: u8) -> bool {
    b & 0xC0 == 0x80
}

/// The next character of `bytes` (or `None` for a malformed sequence) and how many bytes it takes, as the JDK's
/// `UTF_8.Decoder` measures them; a sequence cut off by the end of the input is one malformed sequence.
fn next_utf8(bytes: &[u8]) -> (Option<char>, usize) {
    let b1 = bytes[0];
    let rest = bytes.len();
    match b1 {
        0x00..=0x7F => (Some(char::from(b1)), 1),
        0xC2..=0xDF => {
            if rest < 2 {
                (None, rest)
            } else if !continuation(bytes[1]) {
                (None, 1)
            } else {
                let c = (u32::from(b1 & 0x1F) << 6) | u32::from(bytes[1] & 0x3F);
                (char::from_u32(c), 2)
            }
        }
        0xE0..=0xEF => next_utf8_3(bytes),
        0xF0..=0xF7 => next_utf8_4(bytes),
        _ => (None, 1),
    }
}

fn next_utf8_3(bytes: &[u8]) -> (Option<char>, usize) {
    let b1 = bytes[0];
    let rest = bytes.len();
    let bad_second = |b2: u8| (b1 == 0xE0 && b2 & 0xE0 == 0x80) || !continuation(b2);
    if rest < 3 {
        if rest > 1 && bad_second(bytes[1]) {
            return (None, 1);
        }
        return (None, rest);
    }
    let (b2, b3) = (bytes[1], bytes[2]);
    if bad_second(b2) {
        return (None, 1);
    }
    if !continuation(b3) {
        return (None, 2);
    }
    let c = (u32::from(b1 & 0x0F) << 12) | (u32::from(b2 & 0x3F) << 6) | u32::from(b3 & 0x3F);
    // A surrogate is one malformed sequence of three bytes; char::from_u32 refuses it.
    (char::from_u32(c), 3)
}

fn next_utf8_4(bytes: &[u8]) -> (Option<char>, usize) {
    let b1 = bytes[0];
    let rest = bytes.len();
    let bad_second = |b2: u8| {
        b1 > 0xF4
            || (b1 == 0xF0 && !(0x90..=0xBF).contains(&b2))
            || (b1 == 0xF4 && b2 & 0xF0 != 0x80)
            || !continuation(b2)
    };
    if rest < 4 {
        if b1 > 0xF4 || (rest > 1 && bad_second(bytes[1])) {
            return (None, 1);
        }
        if rest > 2 && !continuation(bytes[2]) {
            return (None, 2);
        }
        return (None, rest);
    }
    let (b2, b3, b4) = (bytes[1], bytes[2], bytes[3]);
    let c = (u32::from(b1 & 0x07) << 18)
        | (u32::from(b2 & 0x3F) << 12)
        | (u32::from(b3 & 0x3F) << 6)
        | u32::from(b4 & 0x3F);
    if !continuation(b2) || !continuation(b3) || !continuation(b4) || !(0x1_0000..=0x10_FFFF).contains(&c) {
        let used = if bad_second(b2) {
            1
        } else if !continuation(b3) {
            2
        } else {
            3
        };
        return (None, used);
    }
    (char::from_u32(c), 4)
}

/// ISO-8859-1: every byte is the code point of the same number.
pub fn decode_latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| char::from(b)).collect()
}

/// A Java regex `\s`: space, tab, line feed, vertical tab, form feed or carriage return.
pub fn is_regex_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r')
}

/// `Character.isSpaceChar`, `\p{Z}` in a Java regex: the Unicode 13 space, line and paragraph separators.
pub fn is_space_separator(c: char) -> bool {
    matches!(
        c,
        ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}'
    )
}

/// `[\p{Z}\s]` in a Java regex.
pub fn is_regex_z_or_space(c: char) -> bool {
    is_regex_space(c) || is_space_separator(c)
}

/// Every run of characters matching `matches` replaced by one space.
pub fn replace_runs(text: &str, matches: impl Fn(char) -> bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_run = false;
    for c in text.chars() {
        if matches(c) {
            if !in_run {
                out.push(' ');
            }
            in_run = true;
        } else {
            out.push(c);
            in_run = false;
        }
    }
    out
}

/// `text.replace(Regex("[\\p{Z}\\s]+"), " ").trim()`: how EPUB metadata, note text and PDF text are tidied.
pub fn collapse_whitespace(text: &str) -> String {
    wordperch_domain::kotlin::trim(&replace_runs(text, is_regex_z_or_space)).to_owned()
}
