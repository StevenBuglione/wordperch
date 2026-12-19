use std::collections::HashMap;

use super::text::{index_of, int, is_space, trim, trimmed};
use wordperch_core::reading::{at, is_blank, units};

pub const CHAPTER_MIN_CHARS: i32 = 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passage {
    pub chapter: i32,
    pub href: String,
    pub start: i32,
    pub end: i32,
    pub text: Vec<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub id: String,
    pub href: String,
    pub start: i32,
    pub end: i32,
    pub quote: String,
    pub body: String,
    pub chapter: Option<i32>,
    pub placement: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scope {
    pub up_to: Option<i32>,
    pub passages: Vec<Passage>,
    pub notes: Vec<Note>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Throws(pub String);

pub fn paragraphs(text: &[u16]) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    let (mut start, mut i) = (0, 0);
    while let Some(&unit) = text.get(i) {
        if unit != 0x0A {
            i += 1;
            continue;
        }
        let mut run = i + 1;
        while text.get(run).is_some_and(|&next| is_space(next)) {
            run += 1;
        }
        let end = text
            .get(i + 1..run)
            .and_then(|gap| gap.iter().rposition(|&next| next == 0x0A))
            .map_or(i + 1, |k| i + k + 2);
        if i > start {
            out.push((int(start), int(i)));
        }
        start = end;
        i = end;
    }
    if start < text.len() {
        out.push((int(start), int(text.len())));
    }
    out
}

pub fn ask_scope<S: std::hash::BuildHasher>(
    sections: &[(String, String)],
    blocks: &HashMap<String, Vec<(i32, i32)>, S>,
    place: Option<(&str, i32)>,
    notes: &[Note],
) -> Result<Scope, Throws> {
    let Some((place, offset)) = place else {
        return Ok(Scope::default());
    };
    if !sections.iter().any(|(href, _)| href == place) {
        return Ok(Scope::default());
    }
    let texts: Vec<Vec<u16>> = sections.iter().map(|(_, text)| units(text)).collect();
    let mut passages = Vec::new();
    let (mut chapter, mut up_to) = (0, 1);
    for ((href, _), text) in sections.iter().zip(&texts) {
        let len = int(text.len());
        if len >= CHAPTER_MIN_CHARS {
            chapter += 1;
        }
        let current = href == place;
        let limit = if current { offset.clamp(0, len) } else { len };
        let here = chapter.max(1);
        let spans = blocks.get(href).cloned().unwrap_or_else(|| paragraphs(text));
        for (start, end) in spans {
            if start >= limit || end > len || end <= start {
                continue;
            }
            let stop = end.min(limit);
            if start < 0 {
                return Err(Throws(wordperch_core::thrown::substring(
                    start.into(),
                    stop.into(),
                    text.len(),
                )));
            }
            let Some(raw) = text.get(at(start)..at(stop)) else {
                continue;
            };
            let (lead, tail) = trimmed(raw);
            if tail - lead >= 2 {
                passages.push(Passage {
                    chapter: here,
                    href: href.clone(),
                    start: start + int(lead),
                    end: stop,
                    text: raw.get(lead..tail).unwrap_or_default().to_vec(),
                });
            }
        }
        if current {
            up_to = here;
            break;
        }
    }
    let in_scope = read_notes(sections, &texts, &passages, notes);
    Ok(Scope {
        up_to: Some(up_to),
        passages,
        notes: in_scope,
    })
}

fn read_notes(sections: &[(String, String)], texts: &[Vec<u16>], passages: &[Passage], notes: &[Note]) -> Vec<Note> {
    let mut read: HashMap<&str, i32> = HashMap::new();
    for p in passages {
        let end = read.entry(&p.href).or_insert(p.end);
        *end = (*end).max(p.end);
    }
    let resources: HashMap<&str, &Vec<u16>> = sections.iter().map(|(h, _)| h.as_str()).zip(texts).collect();
    notes
        .iter()
        .filter_map(|n| {
            if n.start < 0 || n.end <= n.start || read.get(n.href.as_str()).copied().unwrap_or(-1) < n.end {
                return None;
            }
            let selected = resources.get(n.href.as_str())?.get(at(n.start)..at(n.end))?;
            let quote = units(&n.quote);
            if trim(selected) != quote.as_slice() || is_blank(&quote) {
                return None;
            }
            let from = n.start + int(index_of(selected, &quote)?);
            Some(Note {
                start: from,
                end: from + int(quote.len()),
                ..n.clone()
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paragraphs_split_at_line_breaks() {
        assert_eq!(paragraphs(&units("a\n \n\nb\nc\n")), [(0, 1), (5, 6), (7, 8)]);
        assert_eq!(paragraphs(&units("\n\nab")), [(2, 4)]);
    }
}
