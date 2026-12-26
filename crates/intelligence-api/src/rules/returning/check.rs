use std::collections::HashSet;

use serde::Deserialize;
use serde_json::Value;
use wordperch_core::utf16;

use super::ask::{LEAST_POINTS, MOST_POINTS, POINT, QUESTION};
use super::{
    Ask, Line, MOST_FROM, MOST_OPEN, MOST_PATH, MOST_PRESENT, NOW, OPEN, PATH, PRESENT, SHORT, Someone, Spot, Told,
};
use crate::rules::ahead::{Ahead, Met};
use crate::rules::ask::{AskAnswer, sentences};
use crate::rules::scope::{Passage, Scope};
use crate::rules::text::{int, is_space, string, u};

const LEAST_QUOTE: usize = 12;
const LONGEST_QUOTE: usize = 400;
const BESIDE: usize = 250;
const OPENING: [u16; 3] = [0x201C, 0xAB, 0x201E];
const CLOSING: [u16; 3] = [0x201D, 0xBB, 0x201C];
const PLAIN: u16 = 0x22;

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Written {
    name: String,
    text: String,
    passages: Vec<i64>,
    quote: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Answer {
    ideas: bool,
    now: Written,
    short: Written,
    open: Vec<Written>,
    present: Vec<Written>,
    path: Vec<Written>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Question {
    text: String,
    points: Vec<Written>,
}

struct Checking<'a> {
    passages: &'a [Passage],
    read: Vec<u16>,
    ahead: &'a Ahead,
    met: &'a Met,
}

const fn same(unit: u16) -> u16 {
    match unit {
        0x2018 | 0x2019 | 0x201A | 0x2032 => 0x27,
        0x201C | 0x201D | 0x201E | 0xAB | 0xBB | 0x2033 => PLAIN,
        _ => unit,
    }
}

fn even(text: &[u16]) -> (Vec<u16>, Vec<usize>) {
    let (mut units, mut at) = (Vec::with_capacity(text.len()), Vec::with_capacity(text.len()));
    for (index, &unit) in text.iter().enumerate() {
        let unit = if is_space(unit) || unit == 0xA0 {
            0x20
        } else {
            same(unit)
        };
        if unit == 0x20 && units.last().is_none_or(|&before| before == 0x20) {
            continue;
        }
        units.push(unit);
        at.push(index);
    }
    while units.last() == Some(&0x20) {
        units.pop();
        at.pop();
    }
    (units, at)
}

fn found(text: &[u16], words: &[u16]) -> Option<(usize, usize)> {
    let (text, at) = even(text);
    let (words, _) = even(words);
    if words.is_empty() {
        return None;
    }
    let start = text.windows(words.len()).position(|part| part == words)?;
    Some((*at.get(start)?, *at.get(start + words.len() - 1)? + 1))
}

fn numbers(text: &str) -> HashSet<String> {
    let runs = text.split(|c: char| !c.is_numeric());
    runs.filter(|run| !run.is_empty()).map(str::to_owned).collect()
}

fn quoted(text: &[u16]) -> Vec<Vec<u16>> {
    let mut out = Vec::new();
    let mut begun: Option<usize> = None;
    for (at, &unit) in text.iter().enumerate() {
        match begun {
            Some(from) if unit == PLAIN || CLOSING.contains(&unit) => {
                out.push(text.get(from..at).unwrap_or_default().to_vec());
                begun = None;
            }
            None if unit == PLAIN || OPENING.contains(&unit) => begun = Some(at + 1),
            Some(_) | None => {}
        }
    }
    out.extend(begun.and_then(|from| text.get(from..)).map(<[u16]>::to_vec));
    out
}

fn holds_an_address(text: &str) -> bool {
    let named = |part: &str| part.chars().next_back().is_some_and(char::is_alphanumeric);
    let domain = |part: &str| part.chars().take_while(|c| c.is_alphabetic()).count() >= 2;
    text.contains("://")
        || text.split_whitespace().any(|word| {
            let mail = word
                .split_once('@')
                .is_some_and(|(who, at)| named(who) && !at.is_empty());
            mail || word.match_indices('.').any(|(at, _)| {
                let (before, after) = (word.get(..at), word.get(at + 1..));
                before.is_some_and(named) && after.is_some_and(domain)
            })
        })
}

fn beside(passage: &Passage) -> Option<(usize, usize)> {
    let spans = sentences(&passage.text);
    let &(from, first) = spans.first()?;
    let to = spans
        .iter()
        .map(|span| span.1)
        .take_while(|to| to - from <= BESIDE)
        .last();
    Some((from, to.unwrap_or(first).min(from + LONGEST_QUOTE)))
}

fn spot(passage: &Passage, (from, to): (usize, usize)) -> Spot {
    Spot {
        chapter: passage.chapter,
        href: passage.href.clone(),
        start: passage.start + int(from),
        end: passage.start + int(to),
    }
}

impl Checking<'_> {
    fn passage(&self, number: i64) -> Option<&Passage> {
        self.passages.get(usize::try_from(number).ok()?.checked_sub(1)?)
    }

    fn from(&self, line: &Written) -> Option<(Vec<Spot>, Vec<&Passage>)> {
        let mut named = HashSet::new();
        let passages: Vec<&Passage> = line
            .passages
            .iter()
            .filter(|number| named.insert(**number))
            .map(|&number| self.passage(number))
            .collect::<Option<_>>()?;
        if passages.len() > MOST_FROM {
            return None;
        }
        let (first, others) = passages.split_first()?;
        let words = u(line.quote.trim());
        let (from, to) = found(&first.text, &words)?;
        let short = to - from < LEAST_QUOTE.min(first.text.len());
        if short || to - from > LONGEST_QUOTE {
            return None;
        }
        let mut spots = vec![spot(first, (from, to))];
        for other in others {
            spots.push(spot(other, beside(other)?));
        }
        Some((spots, passages))
    }

    fn honest(&self, text: &str, passages: &[&Passage]) -> bool {
        let held: HashSet<String> = passages
            .iter()
            .flat_map(|passage| numbers(&string(&passage.text)))
            .collect();
        !holds_an_address(text)
            && numbers(text).is_subset(&held)
            && quoted(&u(text))
                .iter()
                .all(|words| passages.iter().any(|passage| found(&passage.text, words).is_some()))
            && self.ahead.judge(self.met, &[], text).is_ok()
    }

    fn line(&self, line: &Written, most: usize) -> Option<Line<Spot>> {
        let text = line.text.trim();
        if text.is_empty() || utf16::utf16_len(text) > most {
            return None;
        }
        let (from, passages) = self.from(line)?;
        self.honest(text, &passages).then(|| Line {
            text: text.to_owned(),
            from,
        })
    }

    fn someone(&self, one: &Written) -> Option<Someone<Spot>> {
        let name = one.name.trim();
        let known = !name.is_empty()
            && utf16::utf16_len(name) <= PRESENT
            && !holds_an_address(name)
            && found(&self.read, &u(name)).is_some()
            && self.ahead.judge(self.met, &[], name).is_ok();
        if !known {
            return None;
        }
        let line = self.line(one, PRESENT)?;
        Some(Someone {
            name: name.to_owned(),
            text: line.text,
            from: line.from,
        })
    }

    fn lines(&self, lines: &[Written], most: usize) -> Vec<Line<Spot>> {
        let mut said = HashSet::new();
        let kept = lines.iter().filter_map(|line| self.line(line, most));
        kept.filter(|line| said.insert(line.text.to_lowercase())).collect()
    }
}

fn checking<'a>(passages: &'a [Passage], limit: &Scope, (ahead, met): (&'a Ahead, &'a Met)) -> Checking<'a> {
    let read = limit
        .passages
        .iter()
        .flat_map(|passage| passage.text.iter().copied().chain([0x0A]));
    Checking {
        passages,
        read: read.collect(),
        ahead,
        met,
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Judged {
    #[serde(flatten)]
    line: Written,
    covered: bool,
}

pub(in crate::rules) fn points(
    answer: &Value,
    passages: &[Passage],
    limit: &Scope,
    known: (&Ahead, &Met),
) -> Vec<(Line<Spot>, bool)> {
    let points = answer.get("points").map(Vec::<Judged>::deserialize);
    let points = points.and_then(Result::ok).unwrap_or_default();
    let checking = checking(passages, limit, known);
    let within = |line: &Line<Spot>| line.from.iter().all(|spot| spot.within(limit));
    let kept = points
        .iter()
        .filter_map(|point| Some((checking.line(&point.line, POINT)?, point.covered)));
    kept.filter(|(line, _)| within(line)).collect()
}

pub fn standing(mut about: AskAnswer, limit: &Scope, known: (&Ahead, &Met)) -> Option<AskAnswer> {
    let checking = checking(&limit.passages, limit, known);
    let read: Vec<&Passage> = limit.passages.iter().collect();
    let stands = |text: &String| checking.honest(text, &read);
    about.facts.retain(stands);
    about.because = about.because.filter(stands);
    about.subtitle = about.subtitle.filter(stands);
    (!about.facts.is_empty() || about.because.is_some()).then_some(about)
}

pub fn asked(answer: &Value, passages: &[Passage], limit: &Scope, known: (&Ahead, &Met)) -> Option<Ask<Spot>> {
    let question = Question::deserialize(answer.get("ask")?).ok()?;
    let checking = checking(passages, limit, known);
    let text = question.text.trim();
    let mut points = checking.lines(&question.points, POINT);
    points.truncate(MOST_POINTS);
    let named = question.points.iter().flat_map(|point| &point.passages);
    let sources: Vec<&Passage> = named.filter_map(|&number| checking.passage(number)).collect();
    let good = text.ends_with(['?', '？', '؟'])
        && utf16::utf16_len(text) <= QUESTION
        && points.len() >= LEAST_POINTS
        && checking.honest(text, &sources);
    let ask = Ask {
        text: text.to_owned(),
        points,
    };
    (good && ask.within(limit)).then_some(ask)
}

pub fn told(answer: &Value, passages: &[Passage], limit: &Scope, known: (&Ahead, &Met)) -> Option<Told<Spot>> {
    let answer = Answer::deserialize(answer).ok()?;
    let checking = checking(passages, limit, known);
    let now = checking.line(&answer.now, NOW)?;
    let order = |line: &Line<Spot>| {
        let first = line.from.first()?;
        let at = limit
            .passages
            .iter()
            .position(|read| read.href == first.href && read.start <= first.start && first.start < read.end);
        Some((at?, first.start))
    };
    let mut path = checking.lines(&answer.path, PATH);
    path.sort_by_key(order);
    path.truncate(MOST_PATH);
    let mut open = checking.lines(&answer.open, OPEN);
    open.truncate(MOST_OPEN);
    let mut named = HashSet::new();
    let mut present: Vec<Someone<Spot>> = answer.present.iter().filter_map(|one| checking.someone(one)).collect();
    present.retain(|one| named.insert(one.name.to_lowercase()));
    present.truncate(MOST_PRESENT);
    let told = Told {
        short: checking.line(&answer.short, SHORT),
        now,
        open,
        present,
        ideas: answer.ideas,
        path,
    };
    told.within(limit).then_some(told)
}
