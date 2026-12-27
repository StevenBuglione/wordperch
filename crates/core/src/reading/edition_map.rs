use super::{at, is_blank, length, units};
use crate::utf16;

pub const PASSAGE: i32 = 160;

const SHORTEST: i32 = 16;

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

    pub fn length_of(&self, href: &str) -> Option<i32> {
        self.get(href).map(length)
    }

    fn get(&self, href: &str) -> Option<&[u16]> {
        self.sections
            .iter()
            .find(|s| s.href == href)
            .map(|s| s.units.as_slice())
    }
}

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

pub fn locate(texts: &Texts, href: &str, start: i32, quote: &str) -> Option<(String, i32)> {
    locate_units(texts, href, start, &units(quote))
}

fn index_of(text: &[u16], unit: u16, from: usize) -> Option<usize> {
    text.get(from..)?.iter().position(|u| *u == unit).map(|i| i + from)
}

pub fn place(old: &str, texts: &Texts, href: &str, offset: i32) -> Option<(String, i32)> {
    let old = units(old);
    let len = length(&old);
    if !(0..=len).contains(&offset) {
        return None;
    }
    if len == 0 {
        return texts.get(href).filter(|t| t.is_empty()).map(|_| (href.to_owned(), 0));
    }
    if offset == len || (offset >= SHORTEST && len - offset < SHORTEST) {
        return place_before_units(&old, texts, href, offset);
    }
    for size in [PASSAGE, 60, 24] {
        let mut end = len.min(offset.saturating_add(size));
        if let Some(newline) = index_of(&old, u16::from(b'\n'), at(offset)).map(self::offset)
            && newline >= offset + SHORTEST
            && newline < end
        {
            end = newline;
        }
        let needle = old.get(at(offset)..at(end)).unwrap_or_default();
        if is_blank(needle) || length(needle) < SHORTEST.min(len - offset) {
            continue;
        }
        if let Some(found) = locate_units(texts, href, offset, needle) {
            return Some(found);
        }
    }
    None
}

pub fn place_before(old: &str, texts: &Texts, href: &str, offset: i32) -> Option<(String, i32)> {
    place_before_units(&units(old), texts, href, offset)
}

fn place_before_units(old: &[u16], texts: &Texts, href: &str, offset: i32) -> Option<(String, i32)> {
    let len = length(old);
    if !(1..=len).contains(&offset) {
        return None;
    }
    for size in [PASSAGE, 60, 24] {
        let mut start = (offset - size).max(0);
        let newline = old
            .get(..at(offset))
            .unwrap_or_default()
            .iter()
            .rposition(|u| *u == u16::from(b'\n'))
            .map(self::offset);
        if let Some(newline) = newline
            && newline >= start
            && offset - (newline + 1) >= SHORTEST
        {
            start = newline + 1;
        }
        let needle = old.get(at(start)..at(offset)).unwrap_or_default();
        if is_blank(needle) || length(needle) < SHORTEST.min(offset) {
            continue;
        }
        if let Some((h, found)) = locate_units(texts, href, start, needle) {
            return Some((h, found + length(needle)));
        }
    }
    None
}

pub fn range(old: &str, texts: &Texts, href: &str, start: i32, end: i32) -> Option<(String, i32, i32)> {
    if start < 0 || end <= start || end > length(&units(old)) {
        return None;
    }
    let (from_href, from) = place(old, texts, href, start)?;
    let (to_href, to) = place_before(old, texts, href, end)?;
    (from_href == to_href && to > from).then_some((from_href, from, to))
}

fn heading_units(text: &str) -> Option<Vec<u16>> {
    let line = utf16::lines(text)
        .into_iter()
        .map(utf16::trim)
        .find(|line| !line.is_empty())?;
    Some(line.encode_utf16().take(120).collect())
}

pub fn heading(text: &str) -> Option<String> {
    heading_units(text).map(|h| utf16::from_units(&h))
}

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
