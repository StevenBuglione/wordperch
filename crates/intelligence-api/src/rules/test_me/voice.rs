use std::collections::HashMap;

use super::super::ask::sentences;
use super::super::random::Random;
use super::super::scope::Passage;
use super::super::text::{any_of, is, is_letter, trim_end, words};
use super::people::{Met, Name, People, name_at, word_end};
use super::{Kind, Question, choices, marked};

pub(in crate::rules) const SPOKEN: &[&str] = &[
    "said",
    "asked",
    "cried",
    "replied",
    "answered",
    "exclaimed",
    "whispered",
    "shouted",
    "called",
    "murmured",
    "muttered",
    "returned",
    "added",
    "continued",
    "observed",
    "remarked",
    "repeated",
    "inquired",
    "enquired",
    "declared",
    "agreed",
    "snapped",
    "sighed",
    "yelled",
    "growled",
];
const QUOTES: &[(u16, u16)] = &[(0x201C, 0x201D), (0x2018, 0x2019), (0x22, 0x22), (0xAB, 0xBB)];
const SHORTEST: usize = 30;
const FEWEST_WORDS: usize = 6;
const LONGEST: usize = 140;
const LONGEST_PASSAGE: usize = 420;
const NEWEST: usize = 24;
const TALKING: usize = 4;
const OTHERS: usize = 2;
const FEWEST_LINES: usize = 2;

#[derive(Debug, Clone)]
pub(in crate::rules) struct Spoken {
    pub(in crate::rules) passage: usize,
    pub(in crate::rules) said: (usize, usize),
    pub(in crate::rules) shown: (usize, usize),
    pub(in crate::rules) by: Name,
}

fn speaks(text: &[u16], at: usize) -> Option<usize> {
    let end = word_end(text, at);
    let word = text.get(at..end)?;
    SPOKEN.iter().any(|one| is(word, one)).then_some(end)
}

fn speaker(text: &[u16], after: usize) -> Option<Met> {
    let at = after + usize::from(text.get(after) == Some(&0x20));
    if let Some(verb) = speaks(text, at) {
        let met = name_at(text, verb + 1).filter(|met| text.get(verb) == Some(&0x20) && !met.name.owns())?;
        let joined = text.get(met.end..).is_some_and(|rest| starts(rest, " and "));
        let goes_on = text.get(met.end).is_some_and(|&unit| is_letter(unit.into()));
        return (!joined && !goes_on).then_some(met);
    }
    let met = name_at(text, at).filter(|met| text.get(met.end) == Some(&0x20) && !met.name.owns())?;
    let verb = speaks(text, met.end + 1)?;
    let ends = text.get(verb).is_none_or(|&unit| any_of(",.;:")(unit));
    ends.then_some(Met { end: verb, ..met })
}

fn starts(text: &[u16], with: &str) -> bool {
    text.get(..with.len()).is_some_and(|head| is(head, with))
}

fn opened(text: &[u16], close: usize, (open, shut): (u16, u16)) -> Option<usize> {
    let before = text.get(..close)?;
    let from = before.iter().rposition(|&unit| unit == open)?;
    let inside = before.get(from + 1..)?;
    let even = open != shut || before.iter().filter(|&&unit| unit == open).count() % 2 == 1;
    let clean = open == shut || open == 0x2018 || !inside.contains(&shut);
    let fresh = from == 0 || before.get(from - 1).is_some_and(|&unit| !is_letter(unit.into()));
    (even && clean && fresh).then_some(from + 1)
}

pub(in crate::rules) fn spoken(passage: usize, text: &[u16]) -> Vec<Spoken> {
    let mut out = Vec::new();
    for (close, unit) in text.iter().enumerate() {
        let Some(&marks) = QUOTES.iter().find(|(_, shut)| shut == unit) else {
            continue;
        };
        let stops = close.checked_sub(1).and_then(|at| text.get(at));
        if !stops.is_some_and(|&stop| any_of(",?!-—–…")(stop)) {
            continue;
        }
        let Some(from) = opened(text, close, marks) else {
            continue;
        };
        if let Some(met) = speaker(text, close + 1) {
            out.push(Spoken {
                passage,
                said: (from, close),
                shown: (from - 1, met.end),
                by: met.name,
            });
        }
    }
    out
}

fn line(text: &[u16], (from, close): (usize, usize)) -> Option<(usize, usize)> {
    let mut to = close;
    while to > from && text.get(to - 1).is_some_and(|&unit| any_of(",-—– ")(unit)) {
        to -= 1;
    }
    let said = text.get(from..to)?;
    let first = sentences(said)
        .into_iter()
        .find(|&(start, _)| said.len() - start <= LONGEST)?;
    let start = from + first.0;
    let enough = to - start >= SHORTEST && words(text.get(start..to)?).len() >= FEWEST_WORDS;
    enough.then_some((start, to))
}

fn complete(text: &[u16], one: &Spoken) -> bool {
    let stop = one.said.1.checked_sub(1).and_then(|at| text.get(at));
    let rest = text.get(one.shown.1..).unwrap_or_default();
    let next = rest.iter().position(|unit| QUOTES.iter().any(|(open, _)| open == unit));
    let goes_on = next.is_some_and(|at| {
        let tail = trim_end(rest.get(..at).unwrap_or_default());
        tail.last() == Some(&0x2C)
    });
    stop.is_some_and(|&stop| any_of("?!")(stop)) || !goes_on
}

fn names(text: &[u16], name: &Name) -> bool {
    name.words.iter().any(|word| {
        let word: Vec<u16> = word.encode_utf16().collect();
        text.windows(word.len()).any(|part| part == word.as_slice())
    })
}

pub(super) fn question(passages: &[Passage], people: &People, random: &mut Random) -> Option<Question> {
    let every: Vec<Spoken> = passages
        .iter()
        .enumerate()
        .flat_map(|(at, passage)| spoken(at, &passage.text))
        .collect();
    let mut lines = Lines::new();
    for one in &every {
        lines.entry(&one.by).or_default().push(one.passage);
    }
    let good: Vec<(&Spoken, (usize, usize))> = every
        .iter()
        .rev()
        .filter_map(|one| {
            let text = &passages.get(one.passage)?.text;
            complete(text, one).then_some((one, line(text, one.said)?))
        })
        .take(NEWEST)
        .collect();
    random
        .shuffled(&good)
        .into_iter()
        .find_map(|(one, lit)| asked(passages, people, &lines, one, lit, random))
}

type Lines<'a> = HashMap<&'a Name, Vec<usize>>;

fn others<'a>(people: &People, lines: &Lines<'a>, one: &Spoken, shown: &[u16]) -> Vec<&'a Name> {
    let own = lines.get(&one.by).map_or(&[][..], Vec::as_slice);
    let talked = |theirs: &[usize]| {
        own.iter().any(|&a| {
            let next = theirs.partition_point(|&b| b < a);
            let near = |at: usize| theirs.get(at).is_some_and(|&b| a != b && a.abs_diff(b) <= TALKING);
            near(next) || near(next + 1) || next.checked_sub(1).is_some_and(near)
        })
    };
    let mut found: Vec<(usize, &Name)> = lines
        .iter()
        .filter(|(name, theirs)| {
            name.titled == one.by.titled
                && theirs.len() >= FEWEST_LINES
                && !people.may_be_one(&one.by, name)
                && !names(shown, name)
                && talked(theirs)
        })
        .filter_map(|(name, theirs)| Some((theirs.iter().map(|at| at.abs_diff(one.passage)).min()?, *name)))
        .collect();
    found.sort_by_key(|(apart, name)| (*apart, &name.shown));
    found.into_iter().map(|(_, name)| name).collect()
}

fn asked(
    passages: &[Passage],
    people: &People,
    lines: &Lines<'_>,
    one: &Spoken,
    lit: (usize, usize),
    random: &mut Random,
) -> Option<Question> {
    let passage = passages.get(one.passage)?;
    let ends = sentences(passage.text.get(one.shown.1..)?)
        .first()
        .map_or(0, |first| first.1);
    let start = if one.shown.1 - one.shown.0 <= LONGEST_PASSAGE {
        one.shown.0
    } else {
        lit.0
    };
    let end = one.shown.1
        + if one.shown.1 + ends - start <= LONGEST_PASSAGE {
            ends
        } else {
            0
        };
    let shown = passage.text.get(start..end)?;
    if names(passage.text.get(lit.0..lit.1)?, &one.by) {
        return None;
    }
    let mut picked: Vec<&Name> = Vec::new();
    for name in others(people, lines, one, shown) {
        if picked.len() < OTHERS && picked.iter().all(|known| !people.may_be_one(known, name)) {
            picked.push(name);
        }
    }
    let wrong: [&Name; OTHERS] = picked.try_into().ok()?;
    let (choices, answer) = choices(&one.by.shown, &wrong.map(|name| name.shown.as_str()), random);
    marked(Kind::Voice, passage, (start, end), lit).map(|question| Question {
        choices,
        answer: vec![answer],
        ..question
    })
}
