//! The pieces of Java regular-expression semantics and the string functions the reader's scope is read with, over
//! UTF-16 code units: character classes by code point, `\b`, `$`, and trimming and searching as `java.lang.String`
//! does.

use unicode_general_category::{GeneralCategory as G, get_general_category};

use crate::reading::unit_is_whitespace;
use crate::utf16;

/// `Character.codePointAt(seq, i)`: a surrogate pair as one code point, with how many units it takes.
pub(crate) fn cp_at(text: &[u16], i: usize) -> (u32, usize) {
    let unit = text[i];
    if (0xD800..=0xDBFF).contains(&unit)
        && let Some(&low) = text.get(i + 1)
        && (0xDC00..=0xDFFF).contains(&low)
    {
        return (
            0x1_0000 + ((u32::from(unit) - 0xD800) << 10) + (u32::from(low) - 0xDC00),
            2,
        );
    }
    (u32::from(unit), 1)
}

/// `Character.codePointBefore(seq, i)`.
fn cp_before(text: &[u16], i: usize) -> u32 {
    let unit = text[i - 1];
    if (0xDC00..=0xDFFF).contains(&unit) && i >= 2 && (0xD800..=0xDBFF).contains(&text[i - 2]) {
        return cp_at(text, i - 2).0;
    }
    u32::from(unit)
}

fn category(cp: u32) -> Option<G> {
    char::from_u32(cp).map(get_general_category)
}

/// `\p{Lu}`.
pub(crate) fn is_upper(cp: u32) -> bool {
    category(cp) == Some(G::UppercaseLetter)
}

/// `\p{Ll}`.
pub(crate) fn is_lower(cp: u32) -> bool {
    category(cp) == Some(G::LowercaseLetter)
}

/// `\p{L}`.
pub(crate) fn is_letter(cp: u32) -> bool {
    char::from_u32(cp).is_some_and(utf16::is_letter)
}

/// `\p{N}`.
pub(crate) fn is_number(cp: u32) -> bool {
    char::from_u32(cp).is_some_and(utf16::is_number)
}

fn is_letter_or_digit(cp: u32) -> bool {
    char::from_u32(cp).is_some_and(utf16::is_letter_or_digit)
}

fn is_mark(cp: u32) -> bool {
    category(cp) == Some(G::NonspacingMark)
}

/// `Pattern.hasBaseCharacter`: a non-spacing mark counts as a word character after a letter or digit.
fn has_base(text: &[u16], i: usize) -> bool {
    for x in (0..=i).rev() {
        let cp = cp_at(text, x).0;
        if is_letter_or_digit(cp) {
            return true;
        }
        if !is_mark(cp) {
            return false;
        }
    }
    false
}

fn is_word(cp: u32) -> bool {
    cp == u32::from('_') || is_letter_or_digit(cp)
}

/// Java's `\b` at `i`.
pub(crate) fn boundary(text: &[u16], i: usize) -> bool {
    let left = i > 0 && {
        let cp = cp_before(text, i);
        is_word(cp) || (is_mark(cp) && has_base(text, i - 1))
    };
    let right = i < text.len() && {
        let cp = cp_at(text, i).0;
        is_word(cp) || (is_mark(cp) && has_base(text, i))
    };
    left != right
}

/// Java's `$` without `MULTILINE` at `i`: the end, or before a line terminator that ends the text.
pub(crate) fn dollar(text: &[u16], i: usize) -> bool {
    let len = text.len();
    if i == len {
        return true;
    }
    if i + 2 == len {
        return text[i] == 0x0D && text[i + 1] == 0x0A;
    }
    if i + 1 != len {
        return false;
    }
    match text[i] {
        0x0A => i == 0 || text[i - 1] != 0x0D,
        0x0D | 0x85 | 0x2028 | 0x2029 => true,
        _ => false,
    }
}

/// `\s` in a Java pattern: ASCII whitespace only.
pub(crate) fn is_space(unit: u16) -> bool {
    crate::reading::is_regex_space(unit)
}

/// Where a run of `\s` starting at `i` ends.
pub(crate) fn skip_spaces(text: &[u16], mut i: usize) -> usize {
    while i < text.len() && is_space(text[i]) {
        i += 1;
    }
    i
}

/// Whether `text` holds `word` at `i`, ASCII letters in either case (`(?i)` without `UNICODE_CASE`).
pub(crate) fn ascii_ci_at(text: &[u16], i: usize, word: &str) -> bool {
    let word = word.as_bytes();
    text.get(i..i + word.len()).is_some_and(|here| {
        here.iter()
            .zip(word)
            .all(|(&u, &b)| u == u16::from(b.to_ascii_lowercase()) || u == u16::from(b.to_ascii_uppercase()))
    })
}

/// The range of `text` without whitespace units ([`utf16::is_whitespace`]) at either end.
pub(crate) fn trimmed(text: &[u16]) -> (usize, usize) {
    let start = text.iter().position(|&u| !unit_is_whitespace(u)).unwrap_or(text.len());
    let end = text
        .iter()
        .rposition(|&u| !unit_is_whitespace(u))
        .map_or(start, |i| i + 1);
    (start, end.max(start))
}

/// `text` without whitespace units ([`utf16::is_whitespace`]) at either end.
pub(crate) fn trim(text: &[u16]) -> &[u16] {
    let (start, end) = trimmed(text);
    &text[start..end]
}

/// `text` without whitespace units ([`utf16::is_whitespace`]) at its end.
pub(crate) fn trim_end(text: &[u16]) -> &[u16] {
    let end = text.iter().rposition(|&u| !unit_is_whitespace(u)).map_or(0, |i| i + 1);
    &text[..end]
}

/// `String.indexOf(other)`.
pub(crate) fn index_of(text: &[u16], other: &[u16]) -> Option<usize> {
    if other.is_empty() {
        return Some(0);
    }
    text.windows(other.len()).position(|w| w == other)
}

/// `String.take(n)`.
pub(crate) fn take(text: &[u16], n: usize) -> &[u16] {
    &text[..n.min(text.len())]
}

/// Whether the UTF-16 `text` is exactly `word`.
pub(crate) fn is(text: &[u16], word: &str) -> bool {
    text.iter().copied().eq(word.encode_utf16())
}

/// Text from UTF-16 units, with half a surrogate pair written as `?` ([`utf16::from_units`]).
pub(crate) fn string(units: &[u16]) -> String {
    utf16::from_units(units)
}

/// A count or offset as a 32-bit signed integer, as the wire carries it.
pub(crate) fn int(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// UTF-16 units of `text`.
pub(crate) fn u(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// `Character.isUpperCase(char)` on one unit: `Lu` or `Other_Uppercase`; half a surrogate pair is not.
pub(crate) fn unit_is_upper(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(char::is_uppercase)
}

/// Lower case as `String.toLowerCase(Locale.ROOT)` gives it, final sigma included.
pub(crate) fn lower(text: &[u16]) -> Vec<u16> {
    match String::from_utf16(text) {
        Ok(s) => u(&s.to_lowercase()),
        Err(_) => text
            .iter()
            .flat_map(|&unit| match char::from_u32(u32::from(unit)) {
                Some(c) => c.to_lowercase().collect::<String>().encode_utf16().collect::<Vec<_>>(),
                None => vec![unit],
            })
            .collect(),
    }
}

/// `trim(*chars)`, `trimStart(*chars)` and `trimEnd(*chars)` by a test of one unit.
pub(crate) fn trim_by(text: &[u16], drop: impl Fn(u16) -> bool) -> &[u16] {
    let start = text.iter().position(|&c| !drop(c)).unwrap_or(text.len());
    let end = text.iter().rposition(|&c| !drop(c)).map_or(start, |i| i + 1);
    &text[start..end.max(start)]
}

pub(crate) fn trim_end_by(text: &[u16], drop: impl Fn(u16) -> bool) -> &[u16] {
    let end = text.iter().rposition(|&c| !drop(c)).map_or(0, |i| i + 1);
    &text[..end]
}

/// A test that a unit is one of `chars`.
pub(crate) fn any_of(chars: &str) -> impl Fn(u16) -> bool + '_ {
    move |c| chars.encode_utf16().any(|x| x == c)
}

/// `indexOfAny(chars, from)`.
pub(crate) fn index_of_any(text: &[u16], chars: &str, from: usize) -> Option<usize> {
    let hit = any_of(chars);
    (from..text.len()).find(|&i| hit(text[i]))
}

/// `lastIndexOfAny(chars, from)`: searching back from `from` (at most the last index).
pub(crate) fn last_index_of_any(text: &[u16], chars: &str, from: usize) -> Option<usize> {
    let hit = any_of(chars);
    let from = from.min(text.len().checked_sub(1)?);
    (0..=from).rev().find(|&i| hit(text[i]))
}

/// `indexOf(other, from)`.
pub(crate) fn index_from(text: &[u16], other: &[u16], from: usize) -> Option<usize> {
    if other.is_empty() {
        return Some(from.min(text.len()));
    }
    (from..text.len().saturating_sub(other.len() - 1)).find(|&i| text[i..i + other.len()] == *other)
}

/// `contains(other)`.
pub(crate) fn contains(text: &[u16], other: &[u16]) -> bool {
    index_of(text, other).is_some()
}

/// `removeSuffix(suffix)`.
pub(crate) fn remove_suffix<'a>(text: &'a [u16], suffix: &str) -> &'a [u16] {
    let suffix = u(suffix);
    text.strip_suffix(suffix.as_slice()).unwrap_or(text)
}

/// `replace(Regex("\\s+"), " ")`: runs of ASCII whitespace as one space.
pub(crate) fn squeeze(text: &[u16]) -> Vec<u16> {
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        if is_space(text[i]) {
            out.push(u16::from(b' '));
            i = skip_spaces(text, i);
        } else {
            out.push(text[i]);
            i += 1;
        }
    }
    out
}

/// Whether a unit is an ISO control character (U+0000 to U+001F, U+007F to U+009F).
pub(crate) fn unit_is_control(unit: u16) -> bool {
    unit < 0x20 || (0x7F..=0x9F).contains(&unit)
}

/// `split(' ')`.
pub(crate) fn words(text: &[u16]) -> Vec<&[u16]> {
    text.split(|&c| c == u16::from(b' ')).collect()
}

/// `joinToString(sep)`.
pub(crate) fn join(parts: &[&[u16]], sep: &str) -> Vec<u16> {
    let sep = u(sep);
    let mut out = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            out.extend_from_slice(&sep);
        }
        out.extend_from_slice(part);
    }
    out
}

/// A non-negative ratio rounded to the nearest integer (`Math.round`): half rounds up.
pub(crate) fn round(value: f64) -> usize {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a small non-negative index"
    )]
    let n = value.round() as usize;
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reading::units;

    #[test]
    fn boundaries_and_ends_are_java_s() {
        let text = units("don't stop_now é\u{301}x");
        assert!(boundary(&text, 0) && boundary(&text, 3) && boundary(&text, 4) && boundary(&text, 5));
        // `_` is a word character, and a mark after a letter is part of its word.
        assert!(!boundary(&text, 10) && !boundary(&text, 16) && boundary(&text, 18));
        assert!(dollar(&units("ab\u{85}"), 2) && dollar(&units("ab\r\n"), 2) && !dollar(&units("ab\r\n"), 3));
        assert!(!dollar(&units("ab\r\n"), 1) && dollar(&units("ab\n"), 2));
        assert!(ascii_ci_at(&units("xChApTeR"), 1, "chapter") && !ascii_ci_at(&units("ch"), 0, "chapter"));
        assert_eq!(trim(&units(" \u{3000}a b\u{85} ")), units("a b\u{85}").as_slice());
        assert_eq!(index_of(&units("abcabc"), &units("ca")), Some(2));
    }
}
