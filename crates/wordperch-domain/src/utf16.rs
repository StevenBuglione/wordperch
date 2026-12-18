//! The text rules WordPerch's API and stored formats follow, measured in UTF-16 code units.
//!
//! A string's length is counted in UTF-16 code units, trims drop [`is_whitespace`] characters (Java's whitespace
//! and space separators) and [`is_iso_control`] finds control characters. Rust's own `trim` and `len` differ for some
//! characters.

/// A string's length in UTF-16 code units.
pub fn utf16_len(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

/// Whitespace: Java's `Character.isWhitespace` or `Character.isSpaceChar`.
pub fn is_whitespace(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | '\u{1C}'..='\u{1F}')
        || matches!(
            c,
            ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
                ..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}'
        )
}

/// `text` without [`is_whitespace`] characters at either end.
pub fn trim(text: &str) -> &str {
    text.trim_matches(is_whitespace)
}

/// An ISO control character: U+0000 to U+001F and U+007F to U+009F.
pub fn is_iso_control(c: char) -> bool {
    matches!(c, '\u{0}'..='\u{1F}' | '\u{7F}'..='\u{9F}')
}

/// Blank: empty, or only [`is_whitespace`] characters.
pub fn is_blank(text: &str) -> bool {
    text.chars().all(is_whitespace)
}

/// The first `n` UTF-16 code units. A surrogate pair cut in half leaves its first half, which is written (to SQLite
/// or a reply) as `?`.
pub fn take(text: &str, n: usize) -> std::borrow::Cow<'_, str> {
    let mut units = 0;
    for (at, c) in text.char_indices() {
        let width = c.len_utf16();
        if units + width > n {
            return if units < n {
                std::borrow::Cow::Owned(format!("{}?", &text[..at]))
            } else {
                std::borrow::Cow::Borrowed(&text[..at])
            };
        }
        units += width;
    }
    std::borrow::Cow::Borrowed(text)
}

/// `Character.isLetter`: Unicode categories Lu, Ll, Lt, Lm and Lo (`\p{L}` in a Java regex).
pub fn is_letter(c: char) -> bool {
    use unicode_general_category::GeneralCategory as G;
    matches!(
        unicode_general_category::get_general_category(c),
        G::UppercaseLetter | G::LowercaseLetter | G::TitlecaseLetter | G::ModifierLetter | G::OtherLetter
    )
}

/// `Character.isLetterOrDigit`: a letter or a decimal digit (Nd).
pub fn is_letter_or_digit(c: char) -> bool {
    is_letter(c)
        || unicode_general_category::get_general_category(c) == unicode_general_category::GeneralCategory::DecimalNumber
}

/// `\p{N}` in a Java regex: Nd, Nl and No.
pub fn is_number(c: char) -> bool {
    use unicode_general_category::GeneralCategory as G;
    matches!(
        unicode_general_category::get_general_category(c),
        G::DecimalNumber | G::LetterNumber | G::OtherNumber
    )
}

/// One UTF-16 code unit as [`is_letter_or_digit`] sees it: half a surrogate pair is neither.
pub fn unit_is_letter_or_digit(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(is_letter_or_digit)
}

/// [`is_letter`] on one UTF-16 code unit.
pub fn unit_is_letter(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(is_letter)
}

/// Text from UTF-16 code units as it is written out (to SQLite or a reply): half a surrogate pair becomes `?`.
pub fn from_units(units: &[u16]) -> String {
    char::decode_utf16(units.iter().copied())
        .map(|c| c.unwrap_or('?'))
        .collect()
}

/// `String.substring(start, end)` in UTF-16 code units, written out as [`from_units`] does; `None` out of range.
pub fn substring(text: &str, start: usize, end: usize) -> Option<String> {
    let units: Vec<u16> = text.encode_utf16().collect();
    (start <= end && end <= units.len()).then(|| from_units(&units[start..end]))
}

/// `String.compareTo`: by UTF-16 code unit.
pub fn compare(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// `String.lines()`: split at `\r\n`, `\n` or `\r`.
pub fn lines(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'\n' => {
                out.push(&text[start..at]);
                start = at + 1;
            }
            b'\r' => {
                out.push(&text[start..at]);
                if bytes.get(at + 1) == Some(&b'\n') {
                    at += 1;
                }
                start = at + 1;
            }
            _ => {}
        }
        at += 1;
    }
    out.push(&text[start..]);
    out
}

/// `String.toLongOrNull()`, digits of other scripts included ([`crate::java::number::to_long_or_null`]).
pub fn to_long(text: &str) -> Option<i64> {
    crate::java::number::to_long_or_null(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_utf16_text_rules() {
        assert_eq!(utf16_len("a😀"), 3);
        assert_eq!(trim("\u{A0}\u{1F} name \u{3000}"), "name");
        // NEL is Rust whitespace but not Java's.
        assert_eq!(trim("\u{85}name"), "\u{85}name");
        assert!(is_iso_control('\u{85}') && !is_iso_control('a'));
        assert_eq!(take("ab😀c", 3), "ab?");
        assert_eq!(take("ab😀c", 4), "ab😀");
        assert_eq!(take("abc", 9), "abc");
        assert!(is_blank(" \u{3000}") && !is_blank(" x"));
        assert!(is_letter('é') && is_letter_or_digit('٣') && !is_letter('٣') && !is_letter_or_digit('_'));
        assert!(is_number('Ⅻ') && !is_letter_or_digit('Ⅻ'));
        assert!(!unit_is_letter_or_digit(0xD835) && unit_is_letter(u16::from(b'a')));
        assert_eq!(substring("a😀b", 1, 2).as_deref(), Some("?"));
        assert_eq!(substring("a😀b", 1, 3).as_deref(), Some("😀"));
        assert_eq!(substring("ab", 1, 3), None);
        assert_eq!(compare("\u{FF61}", "😀"), std::cmp::Ordering::Greater);
        assert_eq!(lines("a\r\nb\rc\n"), ["a", "b", "c", ""]);
        assert_eq!(to_long("+12"), Some(12));
        assert_eq!(to_long("-"), None);
        assert_eq!(to_long("9223372036854775808"), None);
        assert_eq!(to_long("1 "), None);
        assert_eq!(to_long("١"), Some(1));
    }
}
