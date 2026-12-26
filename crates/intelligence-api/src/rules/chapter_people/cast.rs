use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use super::evidence::a_persons_title;
use super::line::{Line, quoted};
use super::{Told, YOUNG, clear_of, title};
use crate::rules::ask::sentences;
use crate::rules::numbers::in_paragraphs;
use crate::rules::scope::{Passage, Scope, order};
use crate::rules::story::story;
use crate::rules::test_me::people::{Name, name_at, names_in};

const FEWEST_TIMES: usize = 3;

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
        let passages = story(in_paragraphs(limit).passages);
        let (told, sure) = read(&passages);
        let people = people(&told, &passages, &sure);
        Self { passages, people, told }
    }

    pub(in crate::rules) fn called(&self, name: &str) -> Option<&Person> {
        let shown = |name: &str| self.people.iter().find(|one| one.name.shown == name);
        let units: Vec<u16> = name.encode_utf16().collect();
        shown(name).or_else(|| {
            let (_, met) = names_in(&units).into_iter().next()?;
            let name = self.told.known_as(met.name);
            let same = |one: &&Person| self.told.same_person(&one.name, &name);
            shown(&name.shown).or_else(|| self.people.iter().find(same))
        })
    }

    pub(in crate::rules) fn written(&self) -> HashMap<String, String> {
        let mut written: HashMap<String, String> = HashMap::new();
        for person in &self.people {
            let met = person.mentions.iter().filter_map(|mention| {
                let passage = self.passages.get(mention.passage)?;
                name_at(&passage.text, mention.at)
            });
            for form in met.map(|met| met.name.not_owning().shown) {
                written.entry(form).or_insert_with(|| person.name.shown.clone());
            }
            written.insert(person.name.shown.clone(), person.name.shown.clone());
        }
        written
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
    met.is_some_and(|(_, met)| a_persons_title(&met.name))
}

fn in_order(best: HashMap<i32, Line<'_>>) -> Vec<Line<'_>> {
    let mut best: Vec<Line<'_>> = best.into_values().collect();
    best.sort_by_key(|line| order(line.passage.chapter));
    best
}

fn read(passages: &[Passage]) -> (Told, Vec<Name>) {
    let mut told = Told::default();
    let mut times: HashMap<Name, usize> = HashMap::new();
    let mut sure: Vec<Name> = Vec::new();
    let mut settled: HashSet<Name> = HashSet::new();
    for (at, passage) in passages.iter().enumerate() {
        told.read(at, passage);
        for (_, met) in names_in(&passage.text) {
            let name = told.known_as(met.name);
            let count = times.entry(name.clone()).or_default();
            *count += 1;
            let ready = *count >= FEWEST_TIMES && !settled.contains(&name) && told.a_person(&name);
            let count = *count;
            let more = |one: &&Name| times.get(*one).is_some_and(|&other| other >= count);
            if ready && !sure.iter().filter(more).any(|one| told.may_be_one(one, &name)) {
                settled.insert(name.clone());
                sure.push(name);
            }
        }
    }
    (told, sure)
}

fn people(told: &Told, passages: &[Passage], sure: &[Name]) -> Vec<Person> {
    let sure: HashSet<Name> = sure.iter().map(|name| told.known_as(name.clone())).collect();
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
    met.retain(|one| one.mentions.len() >= FEWEST_TIMES && (told.a_person(&one.name) || sure.contains(&one.name)));
    met.sort_by_key(|one| Reverse(one.mentions.len()));
    let mut kept: Vec<Person> = Vec::new();
    for one in met {
        let certain = |name: &Name| sure.contains(name);
        let stays = |known: &Person| certain(&known.name) && certain(&one.name) && !told.alike(&known.name, &one.name);
        if !kept
            .iter()
            .any(|known| told.may_be_one(&known.name, &one.name) && !stays(known))
        {
            kept.push(one);
        }
    }
    kept
}

impl Told {
    fn alike(&self, a: &Name, b: &Name) -> bool {
        let young = |name: &Name| title(name).is_some_and(|title| YOUNG.contains(&title));
        young(a) || young(b) || (self.a_woman(a).is_some() && self.a_woman(b).is_some())
    }

    fn a_family(&self, word: &str) -> bool {
        self.family.contains(word) || self.grown.contains(word)
    }

    pub(super) fn known_as(&self, name: Name) -> Name {
        let name = self.joined(self.whose(name.not_owning()));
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

#[cfg(test)]
mod tests;
