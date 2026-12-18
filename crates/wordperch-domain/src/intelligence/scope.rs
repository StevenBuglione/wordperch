//! The reader's scope in one edition (Kotlin `assistant/Ask.kt`'s `askScope`): every passage before their place, cut
//! at it, numbered by chapter, and the notes that sit inside what they've read.

use std::collections::HashMap;

use super::text::{index_of, int, is_space, trim, trimmed};
use crate::reading::{at, is_blank, units};

/// Sections shorter than this are front or back matter, not chapters (Kotlin `CHAPTER_MIN_CHARS`).
pub const CHAPTER_MIN_CHARS: i32 = 1000;

/// `AskPassage`: one paragraph read, trimmed, in UTF-16 offsets of its section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passage {
    pub chapter: i32,
    pub href: String,
    pub start: i32,
    pub end: i32,
    pub text: Vec<u16>,
}

/// The parts of a `ReaderNote` the scope keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub id: String,
    pub href: String,
    pub start: i32,
    pub end: i32,
    pub quote: String,
    pub body: String,
    pub chapter: Option<i32>,
    /// Set when the note couldn't be placed in this edition ("left", "review"): it is not explained as a passage.
    pub placement: Option<String>,
}

/// `AskScope`. `up_to` is `None` when nothing is read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scope {
    pub up_to: Option<i32>,
    pub passages: Vec<Passage>,
    pub notes: Vec<Note>,
}

/// Kotlin throws here: a block that starts before its section's text, cut with `substring`. The message is
/// `StringIndexOutOfBoundsException`'s ([`crate::thrown::substring`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Throws(pub String);

/// `paragraphsOf`: `\n\s*\n|\n` splits a section with no blocks.
pub fn paragraphs(text: &[u16]) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    let (mut start, mut i) = (0, 0);
    while i < text.len() {
        if text[i] != 0x0A {
            i += 1;
            continue;
        }
        let mut run = i + 1;
        while run < text.len() && is_space(text[run]) {
            run += 1;
        }
        let end = (i + 1..run).rev().find(|&k| text[k] == 0x0A).map_or(i + 1, |k| k + 1);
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

/// `askScope`, from the edition's `sections` (`reading_resource` by rowid), its `blocks` by section (by spine index,
/// then start), the reader's place (`href`, and its offset or `Int.MAX_VALUE` for a finished book) and their notes in
/// the book (by href, then start).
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
                return Err(Throws(crate::thrown::substring(start.into(), stop.into(), text.len())));
            }
            let raw = &text[at(start)..at(stop)];
            let (lead, tail) = trimmed(raw);
            if tail - lead >= 2 {
                passages.push(Passage {
                    chapter: here,
                    href: href.clone(),
                    start: start + int(lead),
                    end: stop,
                    text: raw[lead..tail].to_vec(),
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

/// The notes inside what's been read, each moved onto its trimmed quote.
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
            let selected = &resources.get(n.href.as_str())?[at(n.start)..at(n.end)];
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
