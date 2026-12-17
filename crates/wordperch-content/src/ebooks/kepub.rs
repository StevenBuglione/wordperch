//! `Kepub`: a Kobo's spans and wrappers taken out of a KEPUB, every other byte of every file kept.
//!
//! Kotlin finds the tags with three Java regexes over the decoded chapter. They are matched by hand here, over
//! UTF-16 units as Java matches them: `CASE_INSENSITIVE` folds ASCII only, `\s` is ASCII whitespace, and `\b` is a
//! change between a word character (`_`, or a letter or digit of Unicode 13) and anything else, where a
//! non-spacing mark after a letter or digit counts as one too ([`crate::java::chars`]).

use crate::java::chars::{is_letter_or_digit, is_non_spacing_mark};
use crate::java::text::decode_utf8;
use crate::zip::ZipFile;

use super::{Failure, io, write};

/// More entries than this refuse the book, as `epub_text_limit`.
const MAX_ENTRIES: usize = 4096;
/// The most of any one entry Kotlin reads (`readNBytes`); the rest of a larger one is dropped.
const MAX_ENTRY: usize = 64 * 1024 * 1024;

/// `Kepub.clean(path)`: the converted EPUB's files, the mimetype first.
pub(super) fn clean(zip: &ZipFile) -> Result<Vec<(String, Vec<u8>)>, Failure> {
    let entries = zip.entries();
    if entries.len() > MAX_ENTRIES {
        return Err(Failure::TextLimit);
    }
    let mimetype = entries.iter().filter(|e| e.name == "mimetype");
    let others = entries.iter().filter(|e| e.name != "mimetype");
    let mut files = Vec::with_capacity(entries.len());
    for entry in mimetype.chain(others).filter(|e| !e.is_directory()) {
        let data = zip.read(entry, MAX_ENTRY).map_err(io)?;
        let lower = entry.name.to_ascii_lowercase();
        let data = if [".xhtml", ".html", ".htm"].iter().any(|s| lower.ends_with(s)) {
            unwrap(&decode_utf8(&data)).into_bytes()
        } else {
            data
        };
        files.push((entry.name.clone(), data));
    }
    write::zip(&files).map(|_| files)
}

/// `Kepub.unwrap(html)`: each `koboSpan` span and the `book-columns` and `book-inner` divs removed, what they
/// hold kept. Spans and divs are matched by depth, so a closing tag goes only with the opening tag it belongs to.
pub fn unwrap(html: &str) -> String {
    let units: Vec<u16> = html.encode_utf16().collect();
    let mut out: Vec<u16> = Vec::with_capacity(units.len());
    let (mut spans, mut divs): (Vec<bool>, Vec<bool>) = (Vec::new(), Vec::new());
    let mut i = 0;
    while i < units.len() {
        let Some(lt) = find(&units, &[u16::from(b'<')], i) else {
            out.extend_from_slice(&units[i..]);
            break;
        };
        out.extend_from_slice(&units[i..lt]);
        // Comments and CDATA pass through whole.
        if let Some(close) = passed_through(&units, lt) {
            out.extend_from_slice(&units[lt..close]);
            i = close;
            continue;
        }
        let gt = find(&units, &[u16::from(b'>')], lt).unwrap_or(units.len() - 1);
        let tag = &units[lt..=gt];
        if let Some(name) = closing(tag) {
            let stack = if name == Name::Span { &mut spans } else { &mut divs };
            if stack.pop() != Some(true) {
                out.extend_from_slice(tag);
            }
        } else if let Some((name, attributes)) = opening(tag).filter(|_| !tag.ends_with(&[0x2F, 0x3E])) {
            let drop = kobo(attributes);
            if name == Name::Span { &mut spans } else { &mut divs }.push(drop);
            if !drop {
                out.extend_from_slice(tag);
            }
        } else {
            out.extend_from_slice(tag);
        }
        i = gt + 1;
    }
    String::from_utf16_lossy(&out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Name {
    Span,
    Div,
}

fn find(units: &[u16], needle: &[u16], from: usize) -> Option<usize> {
    units
        .get(from..)?
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|at| at + from)
}

fn ascii(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// Where a comment or CDATA section starting at `lt` ends (past its close, or the end of the text).
fn passed_through(units: &[u16], lt: usize) -> Option<usize> {
    for (start, end) in [("<!--", "-->"), ("<![CDATA[", "]]>")] {
        if units[lt..].starts_with(&ascii(start)) {
            let end = ascii(end);
            return Some(find(units, &end, lt).map_or(units.len(), |at| at + end.len()));
        }
    }
    None
}

/// Whether `units[at..]` starts with the ASCII `word`, letters in any case.
fn starts_with_ignore_case(units: &[u16], at: usize, word: &str) -> bool {
    let word = word.as_bytes();
    units.len() >= at + word.len()
        && units[at..at + word.len()]
            .iter()
            .zip(word)
            .all(|(&u, &w)| u8::try_from(u).is_ok_and(|u| u.eq_ignore_ascii_case(&w)))
}

/// Java's `\s`.
fn space(unit: u16) -> bool {
    matches!(unit, 0x20 | 0x09 | 0x0A | 0x0B | 0x0C | 0x0D)
}

fn skip_spaces(units: &[u16], mut at: usize) -> usize {
    while units.get(at).copied().is_some_and(space) {
        at += 1;
    }
    at
}

fn name_at(units: &[u16], at: usize) -> Option<(Name, usize)> {
    if starts_with_ignore_case(units, at, "span") {
        Some((Name::Span, at + 4))
    } else if starts_with_ignore_case(units, at, "div") {
        Some((Name::Div, at + 3))
    } else {
        None
    }
}

/// `^</\s*(span|div)\s*>$`.
fn closing(tag: &[u16]) -> Option<Name> {
    if !tag.starts_with(&[0x3C, 0x2F]) {
        return None;
    }
    let (name, after) = name_at(tag, skip_spaces(tag, 2))?;
    let end = skip_spaces(tag, after);
    (end + 1 == tag.len() && tag[end] == 0x3E).then_some(name)
}

/// `<(span|div)\b([^>]*)>`, matching the whole tag: the name and the attributes.
fn opening(tag: &[u16]) -> Option<(Name, &[u16])> {
    if tag.first() != Some(&0x3C) || tag.last() != Some(&0x3E) {
        return None;
    }
    let (name, after) = name_at(tag, 1)?;
    // The tag goes on (at least `>`), so the boundary needs a character that is no word and no mark after one.
    let next = code_point_at(tag, after);
    if word(next) || is_non_spacing_mark(next) {
        return None;
    }
    Some((name, &tag[after..tag.len() - 1]))
}

/// `class\s*=\s*["'][^"']*\bkoboSpan\b|id\s*=\s*["'](book-columns|book-inner)["']`, found anywhere.
fn kobo(attributes: &[u16]) -> bool {
    (0..attributes.len()).any(|at| kobo_class(attributes, at) || kobo_id(attributes, at))
}

/// `=\s*["']` after `\s*` from `at`: where the quoted value starts.
fn value_start(units: &[u16], at: usize) -> Option<usize> {
    let at = skip_spaces(units, at);
    if units.get(at) != Some(&u16::from(b'=')) {
        return None;
    }
    let at = skip_spaces(units, at + 1);
    matches!(units.get(at), Some(0x22 | 0x27)).then_some(at + 1)
}

fn kobo_class(units: &[u16], at: usize) -> bool {
    if !starts_with_ignore_case(units, at, "class") {
        return false;
    }
    let Some(start) = value_start(units, at + 5) else {
        return false;
    };
    let end = units[start..]
        .iter()
        .position(|&u| u == 0x22 || u == 0x27)
        .map_or(units.len(), |p| p + start);
    (start..end.saturating_sub(7)).any(|p| {
        starts_with_ignore_case(units, p, "kobospan") && !left_is_word(units, p) && !right_is_word(units, p + 8)
    })
}

fn kobo_id(units: &[u16], at: usize) -> bool {
    if !starts_with_ignore_case(units, at, "id") {
        return false;
    }
    let Some(start) = value_start(units, at + 2) else {
        return false;
    };
    ["book-columns", "book-inner"]
        .iter()
        .any(|id| starts_with_ignore_case(units, start, id) && matches!(units.get(start + id.len()), Some(0x22 | 0x27)))
}

/// `Character.codePointAt(seq, at)`.
fn code_point_at(units: &[u16], at: usize) -> u32 {
    let high = units[at];
    match units.get(at + 1) {
        Some(&low) if (0xD800..0xDC00).contains(&high) && (0xDC00..0xE000).contains(&low) => {
            0x1_0000 + ((u32::from(high) - 0xD800) << 10) + (u32::from(low) - 0xDC00)
        }
        _ => u32::from(high),
    }
}

/// `Character.codePointBefore(seq, at)`.
fn code_point_before(units: &[u16], at: usize) -> u32 {
    let low = units[at - 1];
    if at >= 2 && (0xDC00..0xE000).contains(&low) && (0xD800..0xDC00).contains(&units[at - 2]) {
        code_point_at(units, at - 2)
    } else {
        u32::from(low)
    }
}

/// `Bound.isWord` without `UNICODE_CHARACTER_CLASS`.
fn word(cp: u32) -> bool {
    cp == u32::from(b'_') || is_letter_or_digit(cp)
}

/// `Pattern.hasBaseCharacter`: walking back over marks, unit by unit, to a letter or digit.
fn has_base_character(units: &[u16], from: usize) -> bool {
    for x in (0..=from).rev() {
        let cp = code_point_at(units, x);
        if is_letter_or_digit(cp) {
            return true;
        }
        if !is_non_spacing_mark(cp) {
            return false;
        }
    }
    false
}

/// The left side of `\b` at `at`.
fn left_is_word(units: &[u16], at: usize) -> bool {
    if at == 0 {
        return false;
    }
    let cp = code_point_before(units, at);
    word(cp) || (is_non_spacing_mark(cp) && has_base_character(units, at - 1))
}

/// The right side of `\b` at `at`, right after a word.
fn right_is_word(units: &[u16], at: usize) -> bool {
    at < units.len() && {
        let cp = code_point_at(units, at);
        word(cp) || (is_non_spacing_mark(cp) && has_base_character(units, at))
    }
}

#[cfg(test)]
mod tests {
    use super::unwrap;

    #[test]
    fn kobo_markup_comes_out_and_everything_else_stays() {
        let html = "<div id=\"book-columns\"><div id='book-inner'><p><span class=\"koboSpan\" id=\"kobo.1.1\">A \
                    <span class=\"koboSpan\">b</span>.</span> <SPAN CLASS='KOBOSPAN'>C</SPAN> <span>d</span></p>\
                    <!-- <span class=\"koboSpan\"> --></div></div>";
        assert_eq!(
            unwrap(html),
            "<p>A b. C <span>d</span></p><!-- <span class=\"koboSpan\"> -->"
        );
        assert_eq!(
            unwrap("<span class=\"koboSpan_\">x</span>"),
            "<span class=\"koboSpan_\">x</span>"
        );
        assert_eq!(
            unwrap("<span class=\"koboSpan\u{301}\">x</span>"),
            "<span class=\"koboSpan\u{301}\">x</span>"
        );
        assert_eq!(unwrap("</span><spanx>"), "</span><spanx>");
        assert_eq!(unwrap("a<span"), "a<span");
    }
}
