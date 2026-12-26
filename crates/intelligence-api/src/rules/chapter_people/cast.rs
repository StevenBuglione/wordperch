use std::cmp::Reverse;
use std::collections::HashMap;

use super::line::{Line, quoted};
use super::{Told, YOUNG, clear_of, named_politely, title};
use crate::rules::ask::sentences;
use crate::rules::numbers::in_paragraphs;
use crate::rules::scope::{Passage, Scope, order};
use crate::rules::test_me::people::{Name, names_in};

const FEWEST_TIMES: usize = 3;
const RANKS: &[&str] = &[
    "Captain",
    "Colonel",
    "Major",
    "Lieutenant",
    "Sergeant",
    "Professor",
    "Doctor",
    "Reverend",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::rules) struct Mention {
    pub(in crate::rules) passage: usize,
    pub(in crate::rules) at: usize,
}

#[derive(Debug)]
pub(in crate::rules) struct Person {
    pub(in crate::rules) name: Name,
    pub(in crate::rules) mentions: Vec<Mention>,
}

#[derive(Debug)]
pub(in crate::rules) struct Cast {
    pub(in crate::rules) passages: Vec<Passage>,
    pub(in crate::rules) people: Vec<Person>,
    told: Told,
}

impl Cast {
    pub(in crate::rules) fn new(limit: &Scope) -> Self {
        let passages = in_paragraphs(limit).passages;
        let told = Told::new(&passages);
        let people = people(&told, &passages);
        Self { passages, people, told }
    }

    pub(in crate::rules) fn called(&self, name: &str) -> Option<&Person> {
        let shown = |name: &str| self.people.iter().find(|one| one.name.shown == name);
        let units: Vec<u16> = name.encode_utf16().collect();
        shown(name).or_else(|| {
            let (_, met) = names_in(&units).into_iter().next()?;
            shown(&self.told.known_as(met.name).shown)
        })
    }

    pub(in crate::rules) fn best(&self, person: &Person) -> Vec<Line<'_>> {
        let mut best: HashMap<i32, Line<'_>> = HashMap::new();
        let read = self.passages.iter().enumerate();
        for line in read.flat_map(|(at, passage)| self.about(person, at, passage)) {
            let known = best.entry(line.passage.chapter).or_insert(line);
            if line.better(known) {
                *known = line;
            }
        }
        if best.is_empty() {
            return self.whole_sentences(&person.mentions);
        }
        in_order(best)
    }

    fn about<'a>(&self, person: &Person, at: usize, passage: &'a Passage) -> Vec<Line<'a>> {
        let quotes = quoted(&passage.text);
        let plain = sentences(&passage.text);
        let plain = plain.into_iter().filter(|&span| clear_of(&quotes, span));
        let told = plain.filter_map(|span| Line::told(passage, span, (true, at)));
        let lines = told.chain(Line::said(passage, (true, at)));
        let own = lines.filter(|(name, _)| self.told.known_as(name.clone()) == person.name);
        own.map(|(_, line)| line).collect()
    }

    pub(in crate::rules) fn whole_sentences(&self, mentions: &[Mention]) -> Vec<Line<'_>> {
        let mut found = HashMap::new();
        for mention in mentions {
            let Some(passage) = self.passages.get(mention.passage) else {
                continue;
            };
            let quotes = quoted(&passage.text);
            let spans = sentences(&passage.text).into_iter();
            let mut around = spans.filter(|&(from, to)| from <= mention.at && mention.at < to);
            let line = around
                .next()
                .filter(|&span| clear_of(&quotes, span))
                .and_then(|span| Line::naming(passage, span, mention.passage));
            if let Some(line) = line {
                found.entry(passage.chapter).or_insert(line);
            }
        }
        in_order(found)
    }
}

pub(in crate::rules) fn has_a_persons_title(name: &str) -> bool {
    let units: Vec<u16> = name.encode_utf16().collect();
    let met = names_in(&units).into_iter().next();
    met.is_some_and(|(_, met)| named_politely(&met.name) || title(&met.name).is_some_and(|one| RANKS.contains(&one)))
}

fn in_order(best: HashMap<i32, Line<'_>>) -> Vec<Line<'_>> {
    let mut best: Vec<Line<'_>> = best.into_values().collect();
    best.sort_by_key(|line| order(line.passage.chapter));
    best
}

fn people(told: &Told, passages: &[Passage]) -> Vec<Person> {
    let mut met: Vec<Person> = Vec::new();
    let mut known: HashMap<Name, usize> = HashMap::new();
    for (passage, one) in passages.iter().enumerate() {
        for (at, found) in names_in(&one.text) {
            let name = told.known_as(found.name);
            let own = *known.entry(name.clone()).or_insert_with(|| {
                met.push(Person {
                    name,
                    mentions: Vec::new(),
                });
                met.len() - 1
            });
            if let Some(person) = met.get_mut(own) {
                person.mentions.push(Mention { passage, at });
            }
        }
    }
    met.retain(|one| one.mentions.len() >= FEWEST_TIMES && told.a_person(&one.name));
    met.sort_by_key(|one| Reverse(one.mentions.len()));
    let mut kept: Vec<Person> = Vec::new();
    for one in met {
        if !kept.iter().any(|known| told.may_be_one(&known.name, &one.name)) {
            kept.push(one);
        }
    }
    kept
}

impl Told {
    fn a_family(&self, word: &str) -> bool {
        let grown =
            |one: &Name| title(one).is_some_and(|title| !YOUNG.contains(&title)) && one.words.as_slice() == [word];
        self.whole.iter().any(|(_, last)| last == word) || self.said.keys().chain(self.did.keys()).any(grown)
    }

    pub(super) fn known_as(&self, name: Name) -> Name {
        let name = self.whose(name.not_owning());
        if let [word] = name.words.as_slice() {
            let plain = Name {
                shown: word.clone(),
                words: vec![word.clone()],
                titled: false,
            };
            let young = title(&name).is_some_and(|title| YOUNG.contains(&title));
            return if young && self.a_person(&plain) && !self.a_family(word) {
                plain
            } else {
                name
            };
        }
        let short = name.first();
        match short {
            Some(short) if self.a_person(&short) => short,
            _ => name,
        }
    }
}
