use std::collections::HashMap;

use super::super::ask::sentences;
use super::super::book_names::{BookNames, Hit};
use super::super::scope::Passage;
use super::super::study::clipped;
use super::super::text::{int, string, u};

const MARKS: [u16; 3] = [0x22, 0x201C, 0x201D];
const PAUSES: [u16; 4] = [0x2C, 0x3A, 0x3B, 0x2014];
const SPACE: u16 = 0x20;
const CAPITALS: usize = 3;

fn bare(text: &[u16], (mut from, mut to): (usize, usize)) -> (usize, usize) {
    let mark = |at: usize| text.get(at).is_some_and(|unit| MARKS.contains(unit));
    if to < from + 2 || (from + 1..to - 1).any(mark) {
        return (from, to);
    }
    from += usize::from(mark(from));
    to -= usize::from(mark(to - 1));
    (from, to)
}

fn sentence(text: &[u16], at: usize) -> (usize, usize) {
    let own = sentences(text).into_iter().find(|&(_, to)| at < to);
    bare(text, own.unwrap_or((0, text.len())))
}

pub(crate) fn begun(text: &[u16], at: usize, limit: usize) -> String {
    Quote::cut(text, sentence(text, at), limit).line
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Quote {
    pub(super) line: String,
    pub(super) from: usize,
    pub(super) to: usize,
    pub(super) whole: bool,
    late: bool,
}

impl Quote {
    fn cut(text: &[u16], (from, to): (usize, usize), limit: usize) -> Self {
        let own = string(text.get(from..to).unwrap_or_default());
        let line = clipped(&own, limit);
        let whole = to - from <= limit;
        let kept = u(&line).len() - usize::from(!whole);
        Self {
            line,
            from,
            to: from + kept,
            whole,
            late: false,
        }
    }

    pub(super) fn around(text: &[u16], (at, end): (usize, usize), limit: usize) -> Self {
        let (from, to) = sentence(text, at);
        let first = Self::cut(text, (from, to), limit);
        if first.holds((at, end)) {
            return first;
        }
        let word = |&start: &usize| text.get(start - 1) == Some(&SPACE);
        let paused = |&start: &usize| start > 1 && text.get(start - 2).is_some_and(|unit| PAUSES.contains(unit));
        let near = |&start: &usize| end.saturating_sub(start) <= limit / 2;
        let starts = || (from + 1..=at).filter(word).filter(near);
        let start = starts().find(paused).or_else(|| starts().next()).unwrap_or(at);
        Self {
            late: true,
            whole: false,
            ..Self::cut(text, (start, to), limit)
        }
    }

    pub(super) fn holds(&self, (at, end): (usize, usize)) -> bool {
        self.from <= at && end <= self.to
    }

    pub(super) fn places(&self, passage: &Passage) -> (i32, i32) {
        let place = |at: usize| (passage.start + int(at)).min(passage.end);
        (place(self.from), place(self.to))
    }

    pub(super) fn shown(&self, passages: &[Passage]) -> Option<String> {
        if self.late {
            return Some(format!("…{}", self.line));
        }
        let opening = if self.from <= 1 { opening(&self.line) } else { 0 };
        let (capitals, rest) = self.line.split_at_checked(opening).filter(|_| opening > 0)?;
        let mut said = String::new();
        for (at, word) in capitals.split_inclusive(' ').enumerate() {
            said.push_str(&spelled(word, at == 0, passages)?);
        }
        Some(said + rest)
    }
}

fn opening(line: &str) -> usize {
    let capital = |word: &str| {
        let letters = word.trim_end_matches(' ');
        letters.chars().filter(|one| one.is_alphabetic()).nth(1).is_some()
            && letters.chars().all(|one| one.is_uppercase() || ".'’".contains(one))
    };
    let run: Vec<&str> = line.split_inclusive(' ').take_while(|word| capital(word)).collect();
    let told = run.len() <= CAPITALS && run.iter().map(|word| word.len()).sum::<usize>() < line.len();
    if told {
        run.iter().map(|word| word.len()).sum()
    } else {
        0
    }
}

fn spelled(word: &str, first: bool, passages: &[Passage]) -> Option<String> {
    let end = word.find(['.', '\'', '’', ' ']).unwrap_or(word.len());
    let (letters, rest) = word.split_at_checked(end)?;
    let low = letters.to_lowercase();
    let mut capital = low.chars();
    let titled: String = capital.next()?.to_uppercase().chain(capital).collect();
    let uses = |form: &str| {
        let form = u(form);
        let own = |passage: &Passage| {
            let words = passage
                .text
                .split(|unit| !char::from_u32(u32::from(*unit)).is_some_and(char::is_alphabetic));
            words.filter(|one| *one == form.as_slice()).count()
        };
        passages.iter().map(own).sum::<usize>()
    };
    let (small, large) = (uses(&low), uses(&titled));
    if small + large == 0 {
        return None;
    }
    Some(if first || large > small { titled } else { low } + &rest.to_lowercase())
}

pub(super) struct Written<'a>(HashMap<&'a str, Vec<Vec<u16>>>);

impl<'a> Written<'a> {
    pub(super) fn of(book: &'a BookNames) -> Self {
        let mut forms: HashMap<&str, Vec<Vec<u16>>> = HashMap::new();
        for (form, name) in book.written() {
            forms.entry(name).or_default().push(u(form));
        }
        Self(forms)
    }

    pub(super) fn span(&self, hit: &Hit, text: &[u16]) -> (usize, usize) {
        let here = text.get(hit.at..).unwrap_or_default();
        let forms = self.0.get(hit.name.as_str()).into_iter().flatten();
        let said = forms.filter(|form| here.starts_with(form)).map(Vec::len).max();
        let word = || here.iter().position(|&unit| unit == SPACE).unwrap_or(here.len());
        (hit.at, hit.at + said.unwrap_or_else(word))
    }
}

pub(super) fn listed(names: &[&str]) -> String {
    match names.split_last() {
        Some((last, [])) => (*last).to_owned(),
        Some((last, before)) => format!("{} and {last}", before.join(", ")),
        None => String::new(),
    }
}
