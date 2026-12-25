use std::collections::HashSet;

use super::super::ask::sentences;
use super::super::random::Random;
use super::super::scope::Passage;
use super::super::text::{any_of, contains, is_lower, is_upper, string, trim_end, words};
use super::people::{People, names_in};
use super::{Choice, Kind, LETTERS, Question, marked};

const SHORTEST: usize = 45;
const LONGEST: usize = 140;
const LONGEST_PASSAGE: usize = 420;
const NEWEST: usize = 12;
const BEST: usize = 12;
const OPENING: usize = 3;
const INITIALS: usize = 3;
const LEANING: &[&str] = &[
    "He",
    "She",
    "It",
    "They",
    "This",
    "That",
    "These",
    "Those",
    "His",
    "Her",
    "Their",
    "Its",
    "And",
    "But",
    "Or",
    "Nor",
    "So",
    "Yet",
    "Then",
    "Thus",
    "Hence",
    "Therefore",
    "However",
    "Such",
    "Here",
    "There",
    "Now",
];
const POINTING: &[&str] = &["this", "these", "those", "such"];

#[derive(Debug, Clone)]
pub(super) struct Line<'a> {
    passage: &'a Passage,
    at: (usize, usize),
    rare: usize,
}

fn stands_alone(text: &[u16]) -> bool {
    let every: Vec<String> = words(text).into_iter().map(string).collect();
    text.first().is_some_and(|&unit| is_upper(unit.into()))
        && every
            .first()
            .is_some_and(|first| !LEANING.contains(&first.trim_end_matches(',')))
        && !every
            .iter()
            .any(|word| POINTING.contains(&word.trim_end_matches([',', ';', ':', '.'])))
}

fn cut_short(text: &[u16]) -> bool {
    let Some((0x2E, before)) = text.split_last() else {
        return false;
    };
    let word = words(before).last().copied().unwrap_or_default();
    word.len() <= INITIALS && word.first().is_some_and(|&unit| is_upper(unit.into()))
}

fn rarest(people: &People, text: &[u16]) -> Option<usize> {
    let inside = |(at, _): &(usize, _)| *at > 0;
    let named = names_in(text).into_iter().filter(inside);
    let words = named.flat_map(|(_, met)| met.name.words);
    words.map(|word| people.chapters(&word)).min()
}

fn good(text: &[u16]) -> bool {
    let has = |chars: &'static str| text.iter().any(|&unit| any_of(chars)(unit));
    (SHORTEST..=LONGEST).contains(&text.len())
        && text.last().is_some_and(|&unit| any_of(".!?")(unit))
        && !has("“”\"«»‘[]_*0123456789")
        && text.iter().any(|&unit| is_lower(unit.into()))
        && stands_alone(text)
        && !cut_short(text)
}

fn lines<'a>(chapter: &'a [Passage], people: &People) -> Vec<Line<'a>> {
    let mut out = Vec::new();
    for passage in chapter.iter().skip(OPENING) {
        let mut before = 0..0;
        for (from, to) in sentences(&passage.text) {
            let begun = passage.text.get(before).unwrap_or_default();
            before = 0..to;
            let Some(text) = passage
                .text
                .get(from..to)
                .filter(|text| good(text) && !cut_short(trim_end(begun)))
            else {
                continue;
            };
            if let Some(rare) = rarest(people, text) {
                out.push(Line {
                    passage,
                    at: (from, to),
                    rare,
                });
            }
        }
    }
    out
}

impl Line<'_> {
    fn text(&self) -> &[u16] {
        self.passage.text.get(self.at.0..self.at.1).unwrap_or_default()
    }

    fn around(&self) -> (usize, usize) {
        let (mut from, mut to) = self.at;
        for (start, end) in sentences(&self.passage.text) {
            if start >= to && end - from <= LONGEST_PASSAGE {
                to = end;
            }
        }
        for (start, end) in sentences(&self.passage.text).into_iter().rev() {
            if end <= from && to - start <= LONGEST_PASSAGE {
                from = start;
            }
        }
        (from, to)
    }
}

fn best<'a, 'b>(lines: impl Iterator<Item = &'b Line<'a>>, random: &mut Random) -> Option<&'b Line<'a>>
where
    'a: 'b,
{
    let mut found: Vec<&Line<'_>> = lines.collect();
    found.sort_by_key(|line| line.rare);
    found.truncate(BEST);
    if found.is_empty() { None } else { random.pick(&found) }
}

fn told_once(passages: &[Passage], line: &Line<'_>) -> bool {
    passages
        .iter()
        .filter(|passage| contains(&passage.text, line.text()))
        .count()
        == 1
}

pub(super) fn chapters(passages: &[Passage]) -> Vec<&[Passage]> {
    passages.chunk_by(|a, b| a.chapter == b.chapter).collect()
}

pub(super) fn place(
    passages: &[Passage],
    people: &People,
    used: &HashSet<i32>,
    random: &mut Random,
) -> Option<Question> {
    let every = chapters(passages);
    let newest = every.get(every.len().saturating_sub(NEWEST)..)?;
    random.shuffled(newest).into_iter().find_map(|chapter| {
        let known = chapter.first().is_none_or(|first| used.contains(&first.chapter));
        let found = if known { Vec::new() } else { lines(chapter, people) };
        let line = best(found.iter(), random).filter(|line| told_once(passages, line))?;
        marked(Kind::Place, line.passage, line.around(), line.at)
    })
}

pub(super) fn ending(chapter: &[Passage]) -> Option<Question> {
    chapter.iter().rev().find_map(|passage| {
        let every = sentences(&passage.text);
        let &(_, to) = every.last()?;
        let fits = every.iter().filter(|(from, _)| to - from <= LONGEST_PASSAGE);
        let from = fits.map(|(from, _)| *from).min().filter(|from| to - from >= SHORTEST)?;
        marked(Kind::Words, passage, (from, to), (from, to)).map(|question| Question { lit: None, ..question })
    })
}

pub(super) fn mixed(steps: &[(String, i32)], random: &mut Random) -> (Vec<Choice>, Vec<String>) {
    let mut places: Vec<usize> = (0..steps.len()).collect();
    while places.is_sorted() {
        random.shuffle(&mut places);
    }
    let choices = places.iter().zip(LETTERS).filter_map(|(&step, id)| {
        let (text, chapter) = steps.get(step)?;
        Some(Choice {
            id: id.to_owned(),
            text: text.clone(),
            chapter: Some(*chapter).filter(|chapter| *chapter > 0),
            name: None,
        })
    });
    let ids = (0..steps.len()).filter_map(|step| places.iter().position(|&place| place == step));
    let answer = ids.filter_map(|at| LETTERS.get(at)).map(|id| (*id).to_owned());
    (choices.collect(), answer.collect())
}
