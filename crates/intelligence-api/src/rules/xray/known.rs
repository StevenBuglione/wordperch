use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use super::{XrayLink, XrayMoment, XrayPerson};
use crate::rules::chapter_people::cast::{Cast, Mention, Person, has_a_persons_title};
use crate::rules::names::NameIndex;
use crate::rules::scope::{Passage, Scope};
use crate::rules::text::{int, string};

const MOMENTS: usize = 5;
const CONNECTIONS: usize = 8;
const FEWEST_TIMES: usize = 3;

#[derive(Debug)]
pub(in crate::rules) struct Entry<'a> {
    pub(in crate::rules) name: String,
    pub(in crate::rules) kind: &'static str,
    pub(in crate::rules) mentions: Vec<Mention>,
    person: Option<&'a Person>,
}

#[derive(Debug)]
pub(in crate::rules) struct Known<'a> {
    cast: &'a Cast,
    up_to: Option<i32>,
    numbered: bool,
    pub(in crate::rules) entries: Vec<Entry<'a>>,
}

impl<'a> Known<'a> {
    pub(in crate::rules) fn new(scope: &Scope, cast: &'a Cast) -> Self {
        let people = cast.people.iter().map(|person| Entry {
            name: person.name.shown.clone(),
            kind: "person",
            mentions: person.mentions.clone(),
            person: Some(person),
        });
        let mut entries: Vec<Entry<'a>> = people.collect();
        let places = places(scope, &cast.passages);
        entries.extend(places.into_iter().filter(|place| cast.called(&place.name).is_none()));
        Self {
            cast,
            up_to: scope.up_to,
            numbered: scope.numbered,
            entries,
        }
    }

    pub(in crate::rules) fn passage(&self, mention: &Mention) -> Option<&Passage> {
        self.cast.passages.get(mention.passage)
    }

    pub(super) fn first_numbered(&self, entry: &Entry<'_>) -> i32 {
        let mut chapters = entry.mentions.iter().filter_map(|one| Some(self.passage(one)?.chapter));
        chapters.find(|&chapter| self.numbered && chapter > 0).unwrap_or(0)
    }

    fn first_printed(&self, entry: &Entry<'_>) -> Option<i32> {
        let first = self.passage(entry.mentions.first()?)?.chapter;
        Some(first).filter(|&chapter| self.numbered && chapter > 0)
    }

    pub(super) fn called(&self, name: &str) -> Option<XrayPerson> {
        let known = |name: &str| self.entries.iter().find(|entry| entry.name == name);
        let entry = known(name).or_else(|| known(&self.cast.called(name)?.name.shown))?;
        self.page(entry)
    }

    pub(in crate::rules) fn by_any_name(&self, wanted: &str) -> Option<XrayPerson> {
        let whole = self.entries.iter().find(|entry| entry.name.to_lowercase() == wanted);
        let entry = whole.or_else(|| {
            let part = |entry: &&Entry<'_>| entry.name.split(' ').any(|word| word.to_lowercase() == wanted);
            self.entries
                .iter()
                .rev()
                .filter(part)
                .max_by_key(|entry| entry.mentions.len())
        })?;
        self.page(entry)
    }

    fn page(&self, entry: &Entry<'_>) -> Option<XrayPerson> {
        let up_to = self.up_to?;
        let mut chapters = vec![0; usize::try_from(up_to).unwrap_or(0)];
        for passage in entry.mentions.iter().filter_map(|mention| self.passage(mention)) {
            let slot = usize::try_from(passage.chapter - 1).ok();
            if let Some(slot) = slot.and_then(|at| chapters.get_mut(at)) {
                *slot += 1;
            }
        }
        let lines = entry.person.map_or_else(
            || self.cast.whole_sentences(&entry.mentions),
            |person| self.cast.best(person),
        );
        let moments = spread(&lines).into_iter().filter_map(|line| {
            let (from, to) = line.at;
            Some(XrayMoment {
                chapter: line.passage.chapter.max(0),
                quote: string(line.passage.text.get(from..to)?),
                href: line.passage.href.clone(),
                start: line.passage.start + int(from),
                end: line.passage.start + int(to),
            })
        });
        Some(XrayPerson {
            name: entry.name.clone(),
            kind: entry.kind,
            up_to: Some(up_to),
            total: int(entry.mentions.len()),
            first_chapter: self.first_printed(entry),
            chapters,
            connections: self.connections(entry),
            moments: moments.collect(),
        })
    }

    fn connections(&self, entry: &Entry<'_>) -> Vec<XrayLink> {
        let within = |entry: &Entry<'_>| -> HashSet<usize> { entry.mentions.iter().map(|one| one.passage).collect() };
        let mine = within(entry);
        let others = self.entries.iter().filter(|other| other.name != entry.name);
        let links = others.map(|other| XrayLink {
            name: other.name.clone(),
            together: int(within(other).intersection(&mine).count()),
        });
        let mut links: Vec<XrayLink> = links.filter(|link| link.together >= 2).collect();
        links.sort_by_key(|link| Reverse(link.together));
        links.truncate(CONNECTIONS);
        links
    }
}

fn places<'a>(scope: &Scope, paragraphs: &[Passage]) -> Vec<Entry<'a>> {
    let mut within: HashMap<&str, Vec<usize>> = HashMap::new();
    for (at, passage) in paragraphs.iter().enumerate() {
        within.entry(passage.href.as_str()).or_default().push(at);
    }
    let mention = |passage: &Passage, at: usize| {
        let place = passage.start + int(at);
        let covers = |&&one: &&usize| {
            let paragraph = paragraphs.get(one);
            paragraph.is_some_and(|one| one.start <= place && place < one.start + int(one.text.len()))
        };
        let own = *within.get(passage.href.as_str())?.iter().find(covers)?;
        let at = usize::try_from(place - paragraphs.get(own)?.start).ok()?;
        Some(Mention { passage: own, at })
    };
    let index = NameIndex::new(&scope.passages);
    let mut order: Vec<Entry<'a>> = Vec::new();
    let mut known: HashMap<&str, usize> = HashMap::new();
    let a_place = |name: &str| !owning(name) && !has_a_persons_title(name) && name != "St";
    let named = |name: &str| index.kind(name) == "place" && a_place(name);
    for hit in index.hits.iter().filter(|hit| named(&hit.name)) {
        let own = *known.entry(hit.name.as_str()).or_insert_with(|| {
            order.push(Entry {
                name: hit.name.clone(),
                kind: "place",
                mentions: Vec::new(),
                person: None,
            });
            order.len() - 1
        });
        let found = scope.passages.get(hit.passage).and_then(|one| mention(one, hit.at));
        if let (Some(entry), Some(found)) = (order.get_mut(own), found) {
            entry.mentions.push(found);
        }
    }
    order.retain(|entry| entry.mentions.len() >= FEWEST_TIMES);
    order
}

fn owning(name: &str) -> bool {
    name.ends_with("'s") || name.ends_with("’s")
}

fn spread<T: Copy>(lines: &[T]) -> Vec<T> {
    let last = lines.len().saturating_sub(1);
    if last < MOMENTS {
        return lines.to_vec();
    }
    let picked = (0..MOMENTS).filter_map(|at| lines.get(at * last / (MOMENTS - 1)).copied());
    picked.collect()
}
