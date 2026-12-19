use unicode_general_category::{GeneralCategory as G, get_general_category};

use wordperch_core::numeric::Saturate;
use wordperch_core::reading::unit_is_whitespace;
use wordperch_core::utf16;

pub(crate) fn cp_at(text: &[u16], i: usize) -> (u32, usize) {
    let Some(&unit) = text.get(i) else {
        return (0, 1);
    };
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

fn cp_before(text: &[u16], i: usize) -> u32 {
    let Some(&unit) = i.checked_sub(1).and_then(|before| text.get(before)) else {
        return 0;
    };
    if (0xDC00..=0xDFFF).contains(&unit)
        && i.checked_sub(2)
            .and_then(|lead| text.get(lead))
            .is_some_and(|lead| (0xD800..=0xDBFF).contains(lead))
    {
        return cp_at(text, i - 2).0;
    }
    u32::from(unit)
}

fn category(cp: u32) -> Option<G> {
    char::from_u32(cp).map(get_general_category)
}

pub(crate) fn is_upper(cp: u32) -> bool {
    category(cp) == Some(G::UppercaseLetter)
}

pub(crate) fn is_lower(cp: u32) -> bool {
    category(cp) == Some(G::LowercaseLetter)
}

pub(crate) fn is_letter(cp: u32) -> bool {
    char::from_u32(cp).is_some_and(utf16::is_letter)
}

pub(crate) fn is_number(cp: u32) -> bool {
    char::from_u32(cp).is_some_and(utf16::is_number)
}

fn is_letter_or_digit(cp: u32) -> bool {
    char::from_u32(cp).is_some_and(utf16::is_letter_or_digit)
}

fn is_mark(cp: u32) -> bool {
    category(cp) == Some(G::NonspacingMark)
}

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

pub(crate) fn dollar(text: &[u16], i: usize) -> bool {
    match text.get(i..) {
        Some([] | [0x0D | 0x85 | 0x2028 | 0x2029]) => true,
        Some([first, second]) => *first == 0x0D && *second == 0x0A,
        Some([0x0A]) => i.checked_sub(1).and_then(|before| text.get(before)) != Some(&0x0D),
        None | Some(_) => false,
    }
}

pub(crate) fn is_space(unit: u16) -> bool {
    wordperch_core::reading::is_regex_space(unit)
}

pub(crate) fn skip_spaces(text: &[u16], mut i: usize) -> usize {
    while text.get(i).is_some_and(|&unit| is_space(unit)) {
        i += 1;
    }
    i
}

pub(crate) fn ascii_ci_at(text: &[u16], i: usize, word: &str) -> bool {
    let word = word.as_bytes();
    text.get(i..i + word.len()).is_some_and(|here| {
        here.iter()
            .zip(word)
            .all(|(&u, &b)| u == u16::from(b.to_ascii_lowercase()) || u == u16::from(b.to_ascii_uppercase()))
    })
}

pub(crate) fn trimmed(text: &[u16]) -> (usize, usize) {
    let start = text.iter().position(|&u| !unit_is_whitespace(u)).unwrap_or(text.len());
    let end = text
        .iter()
        .rposition(|&u| !unit_is_whitespace(u))
        .map_or(start, |i| i + 1);
    (start, end.max(start))
}

pub(crate) fn trim(text: &[u16]) -> &[u16] {
    let (start, end) = trimmed(text);
    text.get(start..end).unwrap_or_default()
}

pub(crate) fn trim_end(text: &[u16]) -> &[u16] {
    let end = text.iter().rposition(|&u| !unit_is_whitespace(u)).map_or(0, |i| i + 1);
    text.get(..end).unwrap_or(text)
}

pub(crate) fn index_of(text: &[u16], other: &[u16]) -> Option<usize> {
    if other.is_empty() {
        return Some(0);
    }
    text.windows(other.len()).position(|w| w == other)
}

pub(crate) fn take(text: &[u16], n: usize) -> &[u16] {
    text.get(..n).unwrap_or(text)
}

pub(crate) fn is(text: &[u16], word: &str) -> bool {
    text.iter().copied().eq(word.encode_utf16())
}

pub(crate) fn string(units: &[u16]) -> String {
    utf16::from_units(units)
}

pub(crate) fn int(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

pub(crate) fn u(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

pub(crate) fn unit_is_upper(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(char::is_uppercase)
}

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

pub(crate) fn trim_by(text: &[u16], drop: impl Fn(u16) -> bool) -> &[u16] {
    let start = text.iter().position(|&c| !drop(c)).unwrap_or(text.len());
    let end = text.iter().rposition(|&c| !drop(c)).map_or(start, |i| i + 1);
    text.get(start..end.max(start)).unwrap_or_default()
}

pub(crate) fn trim_end_by(text: &[u16], drop: impl Fn(u16) -> bool) -> &[u16] {
    let end = text.iter().rposition(|&c| !drop(c)).map_or(0, |i| i + 1);
    text.get(..end).unwrap_or(text)
}

pub(crate) fn any_of(chars: &str) -> impl Fn(u16) -> bool + '_ {
    move |c| chars.encode_utf16().any(|x| x == c)
}

pub(crate) fn index_of_any(text: &[u16], chars: &str, from: usize) -> Option<usize> {
    let hit = any_of(chars);
    let after = text.get(from..)?;
    after.iter().position(|&c| hit(c)).map(|at| at + from)
}

pub(crate) fn last_index_of_any(text: &[u16], chars: &str, from: usize) -> Option<usize> {
    let hit = any_of(chars);
    let from = from.min(text.len().checked_sub(1)?);
    text.get(..=from)?.iter().rposition(|&c| hit(c))
}

pub(crate) fn index_from(text: &[u16], other: &[u16], from: usize) -> Option<usize> {
    if other.is_empty() {
        return Some(from.min(text.len()));
    }
    (from..text.len().saturating_sub(other.len() - 1)).find(|&i| text.get(i..i + other.len()) == Some(other))
}

pub(crate) fn contains(text: &[u16], other: &[u16]) -> bool {
    index_of(text, other).is_some()
}

pub(crate) fn remove_suffix<'a>(text: &'a [u16], suffix: &str) -> &'a [u16] {
    let suffix = u(suffix);
    text.strip_suffix(suffix.as_slice()).unwrap_or(text)
}

pub(crate) fn squeeze(text: &[u16]) -> Vec<u16> {
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while let Some(&unit) = text.get(i) {
        if is_space(unit) {
            out.push(u16::from(b' '));
            i = skip_spaces(text, i);
        } else {
            out.push(unit);
            i += 1;
        }
    }
    out
}

pub(crate) fn unit_is_control(unit: u16) -> bool {
    unit < 0x20 || (0x7F..=0x9F).contains(&unit)
}

pub(crate) fn words(text: &[u16]) -> Vec<&[u16]> {
    text.split(|&c| c == u16::from(b' ')).collect()
}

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

pub(crate) fn round(value: f64) -> usize {
    value.round().saturate()
}

#[cfg(test)]
mod tests {
    use super::*;
    use wordperch_core::reading::units;

    #[test]
    fn boundaries_and_ends_are_java_s() {
        let text = units("don't stop_now é\u{301}x");
        assert!(boundary(&text, 0) && boundary(&text, 3) && boundary(&text, 4) && boundary(&text, 5));
        assert!(!boundary(&text, 10) && !boundary(&text, 16) && boundary(&text, 18));
        assert!(dollar(&units("ab\u{85}"), 2) && dollar(&units("ab\r\n"), 2) && !dollar(&units("ab\r\n"), 3));
        assert!(!dollar(&units("ab\r\n"), 1) && dollar(&units("ab\n"), 2));
        assert!(ascii_ci_at(&units("xChApTeR"), 1, "chapter") && !ascii_ci_at(&units("ch"), 0, "chapter"));
        assert_eq!(trim(&units(" \u{3000}a b\u{85} ")), units("a b\u{85}").as_slice());
        assert_eq!(index_of(&units("abcabc"), &units("ca")), Some(2));
    }
}
