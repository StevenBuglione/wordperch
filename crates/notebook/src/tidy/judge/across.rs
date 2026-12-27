use std::collections::HashSet;

use serde::Deserialize;
use serde_json::Value;
use wordperch_contract::types::NoteSource;
use wordperch_core::utf16;
use wordperch_notebook_api::{Packet, Pair, Side};

use super::{AHEAD, Answer, FACT, IDEA, Judge, Judged, MANY, PAGE, QUOTE, UNREADABLE, known};
use crate::tidy::ahead::Ahead;
use crate::tidy::answer::{Note, number};
use crate::tidy::draft::Target;
use crate::tidy::quotes::{self, Found};
use crate::tidy::said;

const MOST: usize = 2;
const LONGEST_WHY: usize = 240;
const LINE: &str = "tidy_no_such_line";
const NO_PASSAGE: &str = "tidy_no_passage_to_show";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    note: String,
    line: String,
    why: String,
}

type Shown = (NoteSource, String);

pub(super) struct Line {
    page: String,
    block: String,
    shown: Shown,
}

impl Line {
    pub(super) fn new(target: &Target, block: String, shown: Shown) -> Self {
        Self {
            page: target.page.clone(),
            block,
            shown,
        }
    }
}

pub(super) fn apart(packet: &Packet) -> Option<Ahead> {
    let lines = packet.elsewhere.iter();
    let lines: Vec<&str> = lines
        .flat_map(|line| [line.text.as_str(), line.side.quote.as_str()])
        .collect();
    (!lines.is_empty()).then(|| Ahead::new(&lines.join("\n"), known(packet)))
}

impl Judge<'_> {
    pub(super) fn to_show(&self, note: &Note, quote: Option<&Found>) -> Option<Shown> {
        if self.packet.elsewhere.is_empty() {
            return None;
        }
        if let Some(found) = quote {
            return Some((self.passage(found), found.text.clone()));
        }
        let scraps = note.scraps.iter().filter_map(|name| number(name, 's'));
        let mut scraps = scraps.filter_map(|at| self.packet.scraps.get(at));
        let scrap = scraps.find(|scrap| scrap.start.is_some() && !utf16::is_blank(&scrap.quote))?;
        Some((self.source(scrap), scrap.quote.clone()))
    }

    pub(super) fn across(&self, answer: &Answer) -> (Vec<Pair>, Vec<&'static str>) {
        let (mut pairs, mut dropped) = (Vec::new(), Vec::new());
        let (mut notes, mut lines) = (HashSet::new(), HashSet::new());
        for given in answer.across.as_ref().and_then(Value::as_array).into_iter().flatten() {
            match self.pair(given) {
                Ok((note, line, pair)) if pairs.len() < MOST && notes.insert(note) && lines.insert(line) => {
                    pairs.push(pair);
                }
                Ok(_) => dropped.push(MANY),
                Err(code) => dropped.push(code),
            }
        }
        (pairs, dropped)
    }

    fn pair(&self, given: &Value) -> Judged<(usize, usize, Pair)> {
        let given = Given::deserialize(given).map_err(|_| UNREADABLE)?;
        let line = number(&given.line, 'o').ok_or(LINE)?;
        let there = self.packet.elsewhere.get(line).ok_or(LINE)?;
        let note = number(&given.note, 'n').ok_or(PAGE)?;
        let here = self.lines.get(&note).ok_or(NO_PASSAGE)?;
        let why = said::line(&given.why);
        if !said::one_idea(&why) || utf16::utf16_len(&why) > LONGEST_WHY {
            return Err(IDEA);
        }
        if self.ahead.told(&why) {
            return Err(AHEAD);
        }
        let theirs = quotes::plain(&format!("{}\n{}\n{}", there.title, there.text, there.side.quote));
        let known = |quote: &str| {
            let quote = quotes::plain(quote);
            self.said.contains(&quote) || theirs.contains(&quote)
        };
        if !said::quoted(&why).all(known) {
            return Err(QUOTE);
        }
        if !self.facts.numbers_are_known(&why) {
            return Err(FACT);
        }
        let mut places = vec![self.packet.place.clone()];
        places.extend(there.places.iter().cloned());
        let pair = Pair {
            here: Side {
                page: here.page.clone(),
                block: here.block.clone(),
                book: self.packet.book.clone(),
                source: here.shown.0.clone(),
                quote: here.shown.1.clone(),
            },
            there: there.side.clone(),
            why,
            places,
        };
        Ok((note, line, pair))
    }
}
