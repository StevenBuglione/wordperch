use std::collections::{HashMap, HashSet};

use super::chapter_people::cast::{Cast, Mention};
use super::scope::{Passage, Scope};
use super::text::int;
use super::xray::known::Known;
use wordperch_core::utf16::utf16_len;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub name: String,
    pub passage: usize,
    pub at: usize,
}

#[derive(Debug, Default)]
pub struct BookNames {
    pub hits: Vec<Hit>,
    places: HashSet<String>,
    written: HashMap<String, String>,
}

pub(super) fn fitting<'a>(names: impl Iterator<Item = &'a str>, letters: usize) -> impl Iterator<Item = &'a str> {
    let mut told = 0;
    names.take_while(move |name| {
        let first = told == 0;
        told += utf16_len(name) + 2;
        first || told <= letters
    })
}

struct Passages<'a> {
    read: &'a [Passage],
    within: HashMap<&'a str, Vec<usize>>,
}

impl<'a> Passages<'a> {
    fn new(read: &'a [Passage]) -> Self {
        let mut within: HashMap<&str, Vec<usize>> = HashMap::new();
        for (at, passage) in read.iter().enumerate() {
            within.entry(passage.href.as_str()).or_default().push(at);
        }
        for own in within.values_mut() {
            own.sort_by_key(|&at| read.get(at).map(|passage| passage.start));
        }
        Self { read, within }
    }

    fn find(&self, href: &str, place: i32) -> Option<(usize, usize)> {
        let own = self.within.get(href)?;
        let starts = |&at: &usize| self.read.get(at).is_some_and(|passage| passage.start <= place);
        let &at = own.get(own.partition_point(starts).checked_sub(1)?)?;
        let passage = self.read.get(at)?;
        let from = usize::try_from(place - passage.start).ok()?;
        (from < passage.text.len()).then_some((at, from))
    }
}

impl BookNames {
    pub fn new(scope: &Scope) -> Self {
        let cast = Cast::new(scope);
        let known = Known::new(scope, &cast);
        let passages = Passages::new(&scope.passages);
        let mut names = Self::default();
        for entry in &known.entries {
            if entry.kind == "place" {
                names.places.insert(entry.name.clone());
            }
            let place = |mention: &Mention| {
                let paragraph = known.passage(mention)?;
                passages.find(&paragraph.href, paragraph.start + int(mention.at))
            };
            let hits = entry.mentions.iter().filter_map(place).map(|(passage, at)| Hit {
                name: entry.name.clone(),
                passage,
                at,
            });
            names.hits.extend(hits);
        }
        names.hits.sort_by_key(|hit| (hit.passage, hit.at));
        names.written = cast.written();
        names
    }

    pub fn kind(&self, name: &str) -> &'static str {
        if self.places.contains(name) { "place" } else { "person" }
    }

    pub fn people(&self) -> impl Iterator<Item = &Hit> {
        self.hits.iter().filter(|hit| self.kind(&hit.name) == "person")
    }

    pub fn written(&self) -> impl Iterator<Item = (&str, &str)> {
        let places = self.places.iter().map(|place| (place.as_str(), place.as_str()));
        let people = self.written.iter().map(|(form, name)| (form.as_str(), name.as_str()));
        people.chain(places)
    }

    pub fn called(&self, name: &str) -> Option<&str> {
        let place = self.places.get(name).map(String::as_str);
        place.or_else(|| self.written.get(name).map(String::as_str))
    }
}

#[cfg(test)]
mod tests;
