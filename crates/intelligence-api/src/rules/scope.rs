use std::collections::HashMap;

use super::text::{index_of, int, is_space, trim, trimmed};
use wordperch_core::reading::{at, is_blank, units};
use wordperch_reading_api::printed::Begins;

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
    pub numbered: bool,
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
        numbered: false,
        passages,
        notes: in_scope,
    })
}

pub fn label(numbered: bool, chapter: i32) -> String {
    if numbered && chapter > 0 {
        format!("Chapter {chapter}")
    } else {
        "From the book".to_owned()
    }
}

pub fn unprinted(numbered: bool) -> Option<bool> {
    (!numbered).then_some(false)
}

pub const fn order(chapter: i32) -> (i32, bool) {
    (chapter.abs(), chapter <= 0)
}

impl Scope {
    pub const fn prints(&self, chapter: i32) -> bool {
        self.numbered && chapter > 0
    }

    pub fn says(&self, chapter: i32) -> Option<String> {
        self.prints(chapter).then(|| format!("Chapter {chapter}"))
    }

    pub fn label(&self, chapter: i32) -> String {
        label(self.numbered, chapter)
    }

    pub fn called(&self, chapter: i32) -> String {
        if !self.numbered {
            return "a part of the book".to_owned();
        }
        match chapter {
            1.. => format!("chapter {chapter}"),
            0 => "the part before chapter 1".to_owned(),
            after => format!("the part after chapter {}", after.abs()),
        }
    }

    pub fn current(&self) -> Option<i32> {
        self.begun().last().copied()
    }

    pub fn reached(&self) -> Option<i32> {
        self.up_to.filter(|&up_to| self.prints(up_to))
    }

    pub fn begun(&self) -> Vec<i32> {
        let mut begun: Vec<i32> = Vec::new();
        for passage in &self.passages {
            if begun.last() != Some(&passage.chapter) {
                begun.push(passage.chapter);
            }
        }
        begun.extend(self.up_to.filter(|&up_to| up_to > 0 && !begun.contains(&up_to)));
        begun
    }
}

fn named(begins: &[Begins]) -> HashMap<&str, Vec<(i32, i32)>> {
    let mut before = 0;
    let mut named: HashMap<&str, Vec<(i32, i32)>> = HashMap::new();
    for one in begins {
        before = one.number.unwrap_or(before);
        let own = one.number.unwrap_or(-before);
        named.entry(&one.href).or_default().push((one.offset, own));
    }
    named
}

fn cut_at(passage: &Passage, begins: &[(i32, i32)]) -> Vec<Passage> {
    let ends = begins.iter().skip(1).map(|(offset, _)| *offset).chain([i32::MAX]);
    let own = begins.iter().zip(ends);
    let piece = |(&(from, chapter), to): (&(i32, i32), i32)| {
        let (from, to) = (from.max(passage.start), to.min(passage.start + int(passage.text.len())));
        let raw = passage.text.get(at(from - passage.start)..at(to - passage.start))?;
        let (lead, tail) = trimmed(raw);
        let text = raw.get(lead..tail).filter(|text| text.len() >= 2)?;
        let start = from + int(lead);
        let last = to == passage.start + int(passage.text.len());
        Some(Passage {
            chapter,
            href: passage.href.clone(),
            start,
            end: if last { passage.end } else { start + int(text.len()) },
            text: text.to_vec(),
        })
    };
    own.filter(|((from, _), to)| *from < passage.end && *to > passage.start)
        .filter_map(piece)
        .collect()
}

pub fn numbered(scope: Scope, begins: &[Begins], (href, offset): (&str, i32)) -> Scope {
    if scope.up_to.is_none() || begins.iter().all(|one| one.number.is_none()) {
        return scope;
    }
    let after = |one: &Begins| one.href == href && one.offset > offset;
    let last = begins.iter().rposition(|one| one.href == href && one.offset <= offset);
    let reached = last.or_else(|| begins.iter().position(after)?.checked_sub(1));
    let so_far = reached.and_then(|last| begins.get(..=last)).unwrap_or_default();
    let named = named(begins);
    let cut = |passage: Passage| match named.get(passage.href.as_str()) {
        Some(begins) => cut_at(&passage, begins),
        None => vec![Passage { chapter: 0, ..passage }],
    };
    Scope {
        up_to: Some(so_far.iter().rev().find_map(|one| one.number).unwrap_or(0)),
        numbered: true,
        passages: scope.passages.into_iter().flat_map(cut).collect(),
        notes: scope.notes,
    }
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
pub(in crate::rules) mod tests {
    use super::*;

    pub(in crate::rules) fn one_in_each_file(sections: &[(String, String)], place: (&str, i32)) -> Scope {
        let begins = (1..).zip(sections).map(|(number, (href, _))| Begins {
            href: href.clone(),
            offset: 0,
            number: Some(number),
        });
        let read = ask_scope(sections, &HashMap::new(), Some(place), &[]).unwrap();
        numbered(read, &begins.collect::<Vec<_>>(), place)
    }

    fn begins(rows: &[(&str, i32, Option<i32>)]) -> Vec<Begins> {
        let begins = rows.iter().map(|(href, offset, number)| Begins {
            href: (*href).to_owned(),
            offset: *offset,
            number: *number,
        });
        begins.collect()
    }

    fn told(rows: &[(&str, i32, Option<i32>)], place: (&str, i32)) -> (Option<i32>, bool, Vec<(i32, String)>) {
        let line = |name: &str| format!("{name} kept the bell.\n");
        let text = |names: &[&str]| names.iter().map(|name| line(name)).collect::<String>();
        let sections = [
            ("one".to_owned(), text(&["Preface", "Alders", "Birches"])),
            ("two".to_owned(), text(&["Willows", "Cedars_", "Epilogue"])),
        ];
        let read = ask_scope(&sections, &HashMap::new(), Some(place), &[]).unwrap();
        let scope = numbered(read, &begins(rows), place);
        let first = |passage: &Passage| {
            super::super::text::string(&passage.text)
                .split(' ')
                .next()
                .unwrap()
                .to_owned()
        };
        let passages = scope.passages.iter().map(|passage| (passage.chapter, first(passage)));
        (scope.up_to, scope.numbered, passages.collect())
    }

    #[test]
    fn a_file_with_several_chapters_is_cut_where_each_begins() {
        let rows = [
            ("one", 0, None),
            ("one", 23, Some(1)),
            ("one", 45, Some(2)),
            ("two", 0, Some(2)),
            ("two", 23, Some(3)),
            ("two", 46, None),
        ];
        let of = |rows: &[(i32, &str)]| {
            rows.iter()
                .map(|(n, name)| (*n, (*name).to_owned()))
                .collect::<Vec<_>>()
        };
        let whole = [
            (0, "Preface"),
            (1, "Alders"),
            (2, "Birches"),
            (2, "Willows"),
            (3, "Cedars_"),
            (-3, "Epilogue"),
        ];
        assert_eq!(told(&rows, ("two", 69)), (Some(3), true, of(&whole)));
        assert_eq!(told(&rows, ("one", 10)).0, Some(0));
        let begun = told(&rows, ("one", 45));
        assert_eq!((begun.0, begun.2), (Some(2), of(&whole[..2])));
    }

    #[test]
    fn a_book_without_printed_numbers_says_none() {
        let rows = [("one", 0, None), ("two", 0, None)];
        for rows in [&rows[..], &[]] {
            let (up_to, numbered, passages) = told(rows, ("two", 69));
            assert!(up_to.is_some() && !numbered && !passages.is_empty());
        }
    }

    #[test]
    fn paragraphs_split_at_line_breaks() {
        assert_eq!(paragraphs(&units("a\n \n\nb\nc\n")), [(0, 1), (5, 6), (7, 8)]);
        assert_eq!(paragraphs(&units("\n\nab")), [(2, 4)]);
    }
}
