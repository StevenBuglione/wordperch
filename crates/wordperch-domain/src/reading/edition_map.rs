//! Where something in one edition of a book is in another (`shared/core` `EditionMap.kt`, #188): a note's passage, the
//! reader's place, a confirmed range, a section. Everything is found word for word, by UTF-16 offset; a passage that
//! occurs more than once outside its own section, or not at all, has no place. Pinned by `tests/fixtures/reading.json`
//! `editions`.

use super::{at, is_blank, length, units};
use crate::kotlin;

/// The most text taken from beside a place to find it again (`EditionMap.PASSAGE`).
pub const PASSAGE: i32 = 160;

/// The shortest text that may find a place, unless the section has less left.
const SHORTEST: i32 = 16;

/// The sections of the edition searched, each text by its key (`texts: Map<String, String>`).
#[derive(Debug, Clone, Default)]
pub struct Texts {
    sections: Vec<Section>,
}

#[derive(Debug, Clone)]
struct Section {
    href: String,
    text: String,
    units: Vec<u16>,
}

impl Texts {
    /// The sections, as a map: a key given twice keeps its last text.
    pub fn new<I, H, T>(sections: I) -> Self
    where
        I: IntoIterator<Item = (H, T)>,
        H: Into<String>,
        T: AsRef<str>,
    {
        let mut texts = Texts::default();
        for (href, text) in sections {
            let section = Section {
                href: href.into(),
                text: text.as_ref().to_owned(),
                units: units(text.as_ref()),
            };
            match texts.sections.iter_mut().find(|s| s.href == section.href) {
                Some(entry) => *entry = section,
                None => texts.sections.push(section),
            }
        }
        texts
    }

    fn get(&self, href: &str) -> Option<&[u16]> {
        self.sections
            .iter()
            .find(|s| s.href == href)
            .map(|s| s.units.as_slice())
    }
}

/// Every start of `quote` in `text`, overlapping ones included (`indexOf` from each start + 1).
fn occurrences(text: &[u16], quote: &[u16]) -> Vec<usize> {
    if quote.is_empty() {
        return (0..=text.len()).collect();
    }
    text.windows(quote.len())
        .enumerate()
        .filter_map(|(i, window)| (window == quote).then_some(i))
        .collect()
}

fn offset(index: usize) -> i32 {
    i32::try_from(index).unwrap_or(i32::MAX)
}

fn locate_units(texts: &Texts, href: &str, start: i32, quote: &[u16]) -> Option<(String, i32)> {
    if is_blank(quote) {
        return None;
    }
    if let Some(text) = texts.get(href) {
        // `minByOrNull` keeps the first of equally near occurrences.
        let nearest = occurrences(text, quote)
            .into_iter()
            .min_by_key(|at| (i64::from(offset(*at)) - i64::from(start)).abs());
        if let Some(at) = nearest {
            return Some((href.to_owned(), offset(at)));
        }
    }
    let mut found = texts
        .sections
        .iter()
        .flat_map(|s| occurrences(&s.units, quote).into_iter().map(move |at| (&s.href, at)));
    match (found.next(), found.next()) {
        (Some((h, at)), None) => Some((h.clone(), offset(at))),
        _ => None,
    }
}

/// `locate`: where `quote`, once at `start` in section `href`, is in `texts`: in the section with the same key, the
/// occurrence nearest `start`; otherwise the one occurrence in all of them. `None` when it is nowhere, or in several.
pub fn locate(texts: &Texts, href: &str, start: i32, quote: &str) -> Option<(String, i32)> {
    locate_units(texts, href, start, &units(quote))
}

/// `indexOf(char, from)` in UTF-16 units.
fn index_of(text: &[u16], unit: u16, from: usize) -> Option<usize> {
    text.get(from..)?.iter().position(|u| *u == unit).map(|i| i + from)
}

/// `place`: where offset `offset` of section `href`, whose text was `old`, is in `texts`: the text that follows it (up
/// to [`PASSAGE`] units, ending with its paragraph), found as [`locate`] finds a passage, then shorter if that fails.
/// The very end of a section is the end of the section with the same key, if there is one.
pub fn place(old: &str, texts: &Texts, href: &str, offset: i32) -> Option<(String, i32)> {
    let old = units(old);
    let len = length(&old);
    if !(0..=len).contains(&offset) {
        return None;
    }
    if offset == len {
        return texts.get(href).map(|t| (href.to_owned(), length(t)));
    }
    for size in [PASSAGE, 60, 24] {
        let mut end = len.min(offset.saturating_add(size));
        if let Some(newline) = index_of(&old, u16::from(b'\n'), at(offset)).map(self::offset)
            && newline >= offset + SHORTEST
            && newline < end
        {
            end = newline;
        }
        let needle = &old[at(offset)..at(end)];
        if is_blank(needle) || length(needle) < SHORTEST.min(len - offset) {
            continue;
        }
        if let Some(found) = locate_units(texts, href, offset, needle) {
            return Some(found);
        }
    }
    None
}

/// `placeBefore`: where the end of something at offset `offset` of section `href` is in `texts`: the text just before
/// it (up to [`PASSAGE`] units, from the start of its paragraph), found as [`locate`] finds a passage, then shorter.
pub fn place_before(old: &str, texts: &Texts, href: &str, offset: i32) -> Option<(String, i32)> {
    let old = units(old);
    let len = length(&old);
    if !(1..=len).contains(&offset) {
        return None;
    }
    for size in [PASSAGE, 60, 24] {
        let mut start = (offset - size).max(0);
        // `lastIndexOf('\n', offset - 1)`.
        let newline = old[..at(offset)]
            .iter()
            .rposition(|u| *u == u16::from(b'\n'))
            .map(self::offset);
        if let Some(newline) = newline
            && newline >= start
            && offset - (newline + 1) >= SHORTEST
        {
            start = newline + 1;
        }
        let needle = &old[at(start)..at(offset)];
        if is_blank(needle) || length(needle) < SHORTEST.min(offset) {
            continue;
        }
        if let Some((h, found)) = locate_units(texts, href, start, needle) {
            return Some((h, found + length(needle)));
        }
    }
    None
}

/// `range`: where a range of section `href` is in `texts`, only when both its ends are found and stay in order in one
/// section. `None` otherwise: a range is never widened, narrowed or split to fit.
pub fn range(old: &str, texts: &Texts, href: &str, start: i32, end: i32) -> Option<(String, i32, i32)> {
    if start < 0 || end <= start || end > length(&units(old)) {
        return None;
    }
    let (from_href, from) = place(old, texts, href, start)?;
    let (to_href, to) = place_before(old, texts, href, end)?;
    (from_href == to_href && to > from).then_some((from_href, from, to))
}

fn heading_units(text: &str) -> Option<Vec<u16>> {
    let line = kotlin::lines(text)
        .into_iter()
        .map(kotlin::trim)
        .find(|line| !line.is_empty())?;
    Some(line.encode_utf16().take(120).collect())
}

/// `heading`: a section's title in its own text, its first line with words, up to 120 UTF-16 units (a surrogate pair
/// cut in half leaves `?`, as the JVM writes it out).
pub fn heading(text: &str) -> Option<String> {
    heading_units(text).map(|h| kotlin::from_units(&h))
}

/// `section`: the one section of `texts` whose title is the same as `old`'s, or `None`.
pub fn section(old: &str, texts: &Texts) -> Option<String> {
    let title = heading_units(old)?;
    let mut same = texts
        .sections
        .iter()
        .filter(|s| heading_units(&s.text).as_ref() == Some(&title));
    match (same.next(), same.next()) {
        (Some(s), None) => Some(s.href.clone()),
        _ => None,
    }
}
