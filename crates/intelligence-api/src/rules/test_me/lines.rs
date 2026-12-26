use std::collections::HashSet;

use super::super::ask::sentences;
use super::super::random::Random;
use super::super::scope::Passage;
use super::super::text::{any_of, contains, int, is_lower, is_upper, string, trim_end, words};
use super::people::{People, names_in};
use super::{Choice, Kind, LETTERS, Question, marked};

const SHORTEST: usize = 45;
const LONGEST: usize = 140;
const LONGEST_PASSAGE: usize = 420;
const SHORTEST_ENDING: usize = 300;
const LONGEST_ENDING: usize = 600;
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

fn tail(chapter: &[Passage]) -> Option<(Passage, Vec<usize>)> {
    let last = chapter.last()?;
    let mut whole = last.clone();
    let mut begins = vec![last.start];
    for passage in chapter.iter().rev().skip(1) {
        let gap = usize::try_from(whole.start - passage.start - int(passage.text.len()));
        let Some(gap) = gap.ok().filter(|_| passage.href == whole.href) else {
            break;
        };
        if whole.text.len() >= LONGEST_ENDING {
            break;
        }
        let mut text = passage.text.clone();
        text.extend(std::iter::repeat_n(0x0A, gap));
        text.append(&mut whole.text);
        whole = Passage {
            text,
            start: passage.start,
            ..whole
        };
        begins.push(passage.start);
    }
    let begins = begins.iter().filter_map(|at| usize::try_from(at - whole.start).ok());
    let begins = begins.collect();
    Some((whole, begins))
}

fn ended(chapter: &[Passage]) -> Option<Question> {
    let (whole, begins) = tail(chapter)?;
    let to = whole.text.len();
    let fits = |from: &&usize| (SHORTEST_ENDING..=LONGEST_ENDING).contains(&(to - **from));
    let sentence = || {
        let every = sentences(&whole.text).into_iter().map(|(from, _)| from);
        every
            .chain(begins.iter().copied())
            .filter(|from| to - from <= LONGEST_ENDING)
            .min()
    };
    let from = begins.iter().find(fits).copied().or_else(sentence)?;
    let question = marked(Kind::Words, &whole, (from, to), (from, to)).filter(|_| to - from >= SHORTEST)?;
    Some(Question { lit: None, ..question })
}

pub(super) fn ending(chapter: &[Passage]) -> Option<Question> {
    let told = chapter.get(1..).filter(|told| !told.is_empty()).unwrap_or(chapter);
    let mut shorter = (1..=told.len()).rev().filter_map(|to| told.get(..to));
    shorter.find_map(ended)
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
