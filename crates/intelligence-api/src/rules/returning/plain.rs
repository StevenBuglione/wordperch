use std::cmp::Reverse;

use serde::Serialize;

use super::{Cited, Spot, Texts, index};
use crate::rules::ask::sentences;
use crate::rules::numbers::Numbers;
use crate::rules::scope::{Note, Passage, Scope};
use crate::rules::text::{any_of, int, is_letter, is_lower, is_space, is_upper, string, trimmed, u};

const LAST_LINES: usize = 250;
const LONGEST_LINE: usize = 400;
const NEAR: usize = 4_000;
const HIGHLIGHTS: usize = 2;
const CHAPTERS: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Remark {
    pub text: String,
    pub from: Cited,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Named {
    pub number: i32,
    pub title: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plain {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_lines: Option<Cited>,
    pub highlights: Vec<Cited>,
    pub notes: Vec<Remark>,
    pub chapters: Vec<Named>,
}

impl Plain {
    #[must_use]
    pub fn numbered(mut self, limit: &Scope, numbers: &Numbers<'_>) -> Self {
        self.last_lines = self.last_lines.and_then(|lines| of_one_chapter(lines, numbers));
        let notes = self.notes.iter_mut().map(|note| &mut note.from);
        for from in self.last_lines.iter_mut().chain(&mut self.highlights).chain(notes) {
            numbers.put(&mut from.spot);
        }
        let read = numbers.read(&numbers.scope(limit, None), None).into_iter();
        let named = read.filter_map(|chapter| {
            Some(Named {
                number: chapter.number,
                title: chapter.title?,
            })
        });
        let mut named: Vec<Named> = named.collect();
        self.chapters = named.split_off(named.len().saturating_sub(CHAPTERS));
        self
    }
}

fn of_one_chapter(lines: Cited, numbers: &Numbers<'_>) -> Option<Cited> {
    let spot = &lines.spot;
    let Some(begins) = numbers.begins_within(&spot.href, spot.start, spot.end) else {
        return Some(lines);
    };
    let words = u(&lines.quote);
    let (before, after) = words.split_at_checked(index(begins - spot.start))?;
    let heading = after.iter().position(|&unit| unit == u16::from(b'\n'));
    let told = heading.and_then(|to| after.get(to..)).unwrap_or_default();
    let (from, kept) = if tells(told) {
        (begins + int(after.len() - told.len()), told)
    } else if before.is_empty() {
        return Some(lines);
    } else {
        (spot.start, before)
    };
    let (lead, tail) = trimmed(kept);
    let quote = kept.get(lead..tail).filter(|quote| !quote.is_empty())?;
    let start = from + int(lead);
    Some(Cited {
        quote: string(quote),
        spot: Spot {
            start,
            end: start + int(quote.len()),
            ..lines.spot
        },
    })
}

fn tells(words: &[u16]) -> bool {
    let any = |of: fn(u32) -> bool| words.iter().any(|&unit| of(unit.into()));
    any(is_letter) && (any(is_lower) || !any(is_upper))
}

fn whole(text: &[u16], (from, to): (usize, usize)) -> bool {
    let end = text.get(from..to).and_then(<[u16]>::last);
    end.is_some_and(|&mark| any_of(".!?…。！？\"”’»)")(mark))
}

pub fn last_lines(texts: &Texts, chapter: i32, (href, offset): (&str, i32)) -> Option<Cited> {
    let text = texts.get(href)?;
    let read = text.get(..index(offset).min(text.len()))?;
    let near = read.len().saturating_sub(NEAR);
    let skipped = if near == 0 {
        0
    } else {
        near + read.get(near..)?.iter().position(|&unit| is_space(unit))?
    };
    let spans: Vec<(usize, usize)> = sentences(read.get(skipped..)?)
        .into_iter()
        .map(|(from, to)| (from + skipped, to + skipped))
        .collect();
    let told = |&(from, to): &(usize, usize)| whole(read, (from, to)) && read.get(from..to).is_some_and(tells);
    let last = spans.iter().rposition(told)?;
    let (_, end) = *spans.get(last)?;
    let fits = |&&(from, _): &&(usize, usize)| end - from <= LAST_LINES;
    let first = spans.get(..=last)?.iter().rev().take_while(fits).last();
    let start = match first.or_else(|| spans.get(last)).copied() {
        Some((from, _)) if end - from <= LONGEST_LINE => from,
        Some(_) => {
            let cut = end - LAST_LINES;
            cut + read.get(cut..end)?.iter().position(|&unit| is_space(unit))? + 1
        }
        None => return None,
    };
    let spot = Spot {
        chapter,
        href: href.to_owned(),
        start: int(start),
        end: int(end),
    };
    spot.cited(texts)
}

pub fn plain(limit: &Scope, texts: &Texts, newest: &[String]) -> Plain {
    let mut files: Vec<&Passage> = limit.passages.iter().rev().collect();
    files.dedup_by(|one, other| one.href == other.href);
    let last_of = |last: &Passage| last_lines(texts, last.chapter, (&last.href, last.end));
    let nearest = |note: &&Note| {
        let at = limit.passages.iter().rposition(|read| read.href == note.href);
        Reverse((at, note.start))
    };
    let from = |note: &Note| {
        let read = limit.passages.iter().find(|read| read.href == note.href)?;
        let spot = Spot {
            chapter: read.chapter,
            href: note.href.clone(),
            start: note.start,
            end: note.end,
        };
        spot.cited(texts)
    };
    let mut marked: Vec<_> = limit.notes.iter().filter(|note| note.body.trim().is_empty()).collect();
    marked.sort_by_key(nearest);
    let written = newest
        .iter()
        .filter_map(|id| limit.notes.iter().find(|note| note.id == *id))
        .find(|note| !note.body.trim().is_empty());
    Plain {
        last_lines: files.into_iter().take(2).find_map(last_of),
        highlights: marked.into_iter().filter_map(from).take(HIGHLIGHTS).collect(),
        notes: written
            .and_then(|note| {
                Some(Remark {
                    text: note.body.trim().to_owned(),
                    from: from(note)?,
                })
            })
            .into_iter()
            .collect(),
        chapters: Vec::new(),
    }
}

#[cfg(test)]
mod tests;
