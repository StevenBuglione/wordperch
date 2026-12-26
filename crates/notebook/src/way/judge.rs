use std::collections::HashSet;

use serde::Deserialize;
use serde_json::Value;
use wordperch_core::utf16;
use wordperch_notebook_api::{Goal, Reworked, Trying};

use super::ask::{drawn, lines};
use super::{CUE, NAME};
use crate::tidy::ahead::Ahead;
use crate::tidy::{Facts, line, number, one_idea, question, quoted, quotes};

const UNREADABLE: &str = "trial_unreadable";
const BLOCK: &str = "trial_line_not_its_own";
const AHEAD: &str = "trial_past_the_reader";
const QUOTE: &str = "trial_quote_not_read";
const IDEA: &str = "trial_not_one_idea";
const FACT: &str = "trial_fact_not_in_the_book";
const EMPTY: &str = "trial_leaves_nothing";
const LONGEST_CUE: usize = 120;
const LONGEST_NAME: usize = 60;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    line: String,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    cue: String,
    #[serde(default)]
    name: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    lines: Vec<Given>,
}

pub(crate) fn cue(text: &str) -> Option<String> {
    let text = line(text);
    (question(&text) && utf16::utf16_len(&text) <= LONGEST_CUE).then_some(text)
}

pub(crate) fn name(text: &str) -> Option<String> {
    let text = line(text);
    let text = text.trim_end_matches('.');
    let fits = !utf16::is_blank(text) && utf16::utf16_len(text) <= LONGEST_NAME;
    fits.then(|| text.to_owned())
}

struct Judge {
    ahead: Ahead,
    facts: Facts,
    said: String,
}

impl Judge {
    fn new(trying: &Trying) -> Self {
        let read = trying.reading.read.iter().map(|passage| passage.text.as_str());
        let page = trying.page.blocks.iter().map(|held| held.text.as_str());
        let known: Vec<&str> = [trying.title.as_str(), trying.page.title.as_str()]
            .into_iter()
            .chain(read)
            .chain(page)
            .collect();
        let last = trying.reading.read.iter().filter_map(|passage| passage.chapter).max();
        let chapters = last.and_then(|last| u64::try_from(last).ok()).unwrap_or(0);
        Self {
            ahead: Ahead::new(&trying.reading.unread, known.iter().copied()),
            facts: Facts::new(known.iter().copied(), chapters),
            said: quotes::plain(&known.join("\n")),
        }
    }

    fn never_misleads(&self, text: &str) -> Result<(), &'static str> {
        if self.ahead.told(text) {
            return Err(AHEAD);
        }
        let misquoted = quoted(text).any(|quote| !self.said.contains(&quotes::plain(quote)));
        if misquoted { Err(QUOTE) } else { Ok(()) }
    }

    fn reworded(&self, text: &str) -> Result<String, &'static str> {
        if utf16::is_blank(text) {
            return Ok(String::new());
        }
        if !one_idea(text) {
            return Err(IDEA);
        }
        let text = line(text);
        if self.facts.numbers_are_known(&text) {
            Ok(text)
        } else {
            Err(FACT)
        }
    }
}

pub(crate) fn judged(trying: &Trying, answer: &Value) -> Result<Vec<Reworked>, &'static str> {
    let answer = Answer::deserialize(answer).map_err(|_| UNREADABLE)?;
    let judge = Judge::new(trying);
    for given in &answer.lines {
        for text in [given.text.as_deref().unwrap_or_default(), &given.cue, &given.name] {
            judge.never_misleads(text)?;
        }
    }
    let own = lines(trying);
    let (rule, layout) = (matches!(trying.goal, Goal::Rule(_)), drawn(&trying.layout));
    let (mut seen, mut out, mut refused) = (HashSet::new(), Vec::new(), None);
    for given in &answer.lines {
        let held = number(&given.line, 'b').and_then(|at| own.get(at)).ok_or(BLOCK)?;
        if !seen.insert(held.id.as_str()) {
            return Err(BLOCK);
        }
        let text = match given.text.as_deref().filter(|_| rule).map(|text| judge.reworded(text)) {
            Some(Err(code)) => {
                refused = Some(code);
                continue;
            }
            Some(Ok(text)) => Some(text).filter(|text| *text != held.text),
            None => None,
        };
        let gone = text.as_ref().is_some_and(String::is_empty);
        let new = |field: &str, made: Option<String>| {
            let held = held.fields.get(field).and_then(Value::as_str);
            made.filter(|made| layout && !gone && held != Some(made))
        };
        let reworked = Reworked {
            block: held.id.clone(),
            cue: new(CUE, cue(&given.cue)),
            name: new(NAME, name(&given.name)),
            text,
        };
        if reworked.text.is_some() || reworked.cue.is_some() || reworked.name.is_some() {
            out.push(reworked);
        }
    }
    let taken = |id: &str| out.iter().any(|new| new.block == id && new.text.as_deref() == Some(""));
    let left = trying
        .page
        .blocks
        .iter()
        .any(|held| !utf16::is_blank(&held.text) && !taken(&held.id));
    match refused {
        _ if !left => Err(EMPTY),
        Some(code) if out.is_empty() => Err(code),
        _ => Ok(out),
    }
}
