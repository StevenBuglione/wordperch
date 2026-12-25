use std::collections::HashSet;

use serde::Serialize;

use super::random::{Random, hash_code};
use super::recap::chapter_title;
use super::returning::{Ask, Cited, Line, Spot, Told};
use super::scope::{Passage, Scope};
use super::text::{int, string, u};

mod judge;
mod lines;
mod people;
mod voice;

pub use judge::{Judged, Judging, LONGEST_SAID, judged, judging, said};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Order,
    Voice,
    Place,
    Words,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Choice {
    pub id: String,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chapter: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Lit {
    pub start: i32,
    pub end: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Question {
    pub id: String,
    pub kind: Kind,
    pub choices: Vec<Choice>,
    pub answer: Vec<String>,
    pub from: Cited,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lit: Option<Lit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chapter: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub judged: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Chapter {
    pub number: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Round {
    pub round: String,
    pub chapters: Vec<Chapter>,
    pub questions: Vec<Question>,
}

const MADE: &str = "1";
const FEWEST: usize = 2;
const FEWEST_CHAPTERS: usize = 3;
const FEWEST_STEPS: usize = 3;
const LONGEST_STEP: usize = 90;
const LETTERS: [&str; 4] = ["a", "b", "c", "d"];

#[derive(Debug, Clone, Copy, Default)]
pub struct Kept<'a> {
    pub told: Option<&'a Told<Cited>>,
    pub ask: Option<&'a Ask<Cited>>,
}

fn named(whose: &str, path: &[Line<Cited>], ask: Option<&Ask<Cited>>) -> String {
    let mut parts = vec![MADE, whose];
    let points = ask.iter().flat_map(|ask| &ask.points);
    parts.extend(path.iter().chain(points).map(|line| line.text.as_str()));
    parts.extend(ask.map(|ask| ask.text.as_str()));
    let every = parts.join("\n");
    let bytes = every.bytes();
    let hash = bytes.fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

fn followed(limit: &Scope, path: &[Line<Cited>], random: &mut Random) -> Option<Question> {
    let told = path.get(path.len().saturating_sub(LETTERS.len())..)?;
    let at = |line: &Line<Cited>| {
        let spot = &line.from.first()?.spot;
        let holds = |read: &Passage| read.href == spot.href && read.start <= spot.start && spot.end <= read.end;
        limit.passages.iter().position(holds)
    };
    let places: Vec<usize> = told.iter().map(at).collect::<Option<_>>()?;
    let steps: Vec<(String, i32)> = told
        .iter()
        .filter_map(|line| Some((line.text.clone(), line.from.first()?.spot.chapter)))
        .collect();
    let short = steps.iter().all(|(text, _)| u(text).len() <= LONGEST_STEP);
    let from = told.last()?.from.first()?.clone();
    let good = steps.len() >= FEWEST_STEPS && short && places.is_sorted_by(|a, b| a < b);
    good.then(|| {
        let (choices, answer) = lines::mixed(&steps, random);
        Question {
            choices,
            answer,
            ..plain(Kind::Order, from)
        }
    })
}

fn in_words(limit: &Scope, ask: Option<&Ask<Cited>>, judges: bool) -> Option<Question> {
    if let Some(ask) = ask {
        let from = ask.points.first()?.from.first()?.clone();
        return Some(Question {
            prompt: Some(ask.text.clone()),
            judged: Some(judges),
            ..plain(Kind::Words, from)
        });
    }
    let finished = limit.up_to? - 1;
    let every = lines::chapters(&limit.passages);
    let chapter = every
        .iter()
        .find(|chapter| chapter.first().is_some_and(|first| first.chapter == finished))?;
    lines::ending(chapter).map(|question| Question {
        chapter: Some(finished),
        judged: Some(judges),
        ..question
    })
}

pub fn round(limit: &Scope, kept: Kept<'_>, judges: bool, whose: &str) -> Round {
    let path = kept.told.map_or(&[][..], |told| told.path.as_slice());
    let round = named(whose, path, kept.ask);
    let mut random = Random::new(hash_code(&u(&round)));
    let passages = &limit.passages;
    let people = people::People::new(passages);
    let voice = voice::question(passages, &people, &mut random);
    let order = followed(limit, path, &mut random);
    let numbered = 1..=limit.up_to.unwrap_or(0);
    let chapters: Vec<Chapter> = numbered
        .map(|number| Chapter {
            number,
            title: chapter_title(limit, number),
        })
        .collect();
    let mut used: HashSet<i32> = voice.iter().map(|voice| voice.from.spot.chapter).collect();
    let places = if chapters.len() < FEWEST_CHAPTERS {
        0
    } else {
        1 + usize::from(voice.is_none())
    };
    let mut questions: Vec<Question> = order.into_iter().chain(voice).collect();
    for _ in 0..places {
        if let Some(place) = lines::place(passages, &people, &used, &mut random) {
            used.insert(place.from.spot.chapter);
            questions.push(place);
        }
    }
    questions.extend(in_words(limit, kept.ask, judges));
    if questions.len() < FEWEST {
        questions.clear();
    }
    for (at, question) in questions.iter_mut().enumerate() {
        question.id = format!("q{}", at + 1);
    }
    Round {
        round,
        chapters,
        questions,
    }
}

fn plain(kind: Kind, from: Cited) -> Question {
    Question {
        id: String::new(),
        kind,
        choices: Vec::new(),
        answer: Vec::new(),
        from,
        lit: None,
        prompt: None,
        chapter: None,
        judged: None,
    }
}

fn choices(right: &str, wrong: &[&str], random: &mut Random) -> (Vec<Choice>, String) {
    let mut texts = vec![right];
    texts.extend(wrong);
    random.shuffle(&mut texts);
    let answer = texts.iter().position(|text| *text == right).unwrap_or(0);
    let choices = texts.iter().zip(LETTERS).map(|(text, id)| Choice {
        id: id.to_owned(),
        text: (*text).to_owned(),
        chapter: None,
    });
    (
        choices.collect(),
        LETTERS.get(answer).copied().unwrap_or("a").to_owned(),
    )
}

fn marked(kind: Kind, passage: &Passage, (from, to): (usize, usize), lit: (usize, usize)) -> Option<Question> {
    let from_passage = Cited {
        spot: Spot {
            chapter: passage.chapter,
            href: passage.href.clone(),
            start: passage.start + int(from),
            end: passage.start + int(to),
        },
        quote: string(passage.text.get(from..to)?),
    };
    Some(Question {
        lit: Some(Lit {
            start: int(lit.0.checked_sub(from)?),
            end: int(lit.1.checked_sub(from)?),
        }),
        ..plain(kind, from_passage)
    })
}

#[cfg(test)]
#[path = "test_me/tests.rs"]
mod tests;
