use std::collections::{BTreeMap, BTreeSet};

use wordperch_core::names::{Given, Parts, filed, fold, parts, people};
use wordperch_library_api::fitting::{
    About, Candidate, Joined, NewBook, Refused, Renamed, Shelf, ShelfBook, Verdict, Why,
};

use super::{others, settle};

const SAME: u32 = 100;
const SHORTENED: u32 = 90;
pub(crate) const MIDDLE_LEFT_OUT: u32 = 80;
pub(crate) const TURNED_AROUND: u32 = 70;
pub(crate) const INITIAL: u32 = 65;
const SURNAME_ONLY: u32 = 40;
const SUFFIX_LEFT_OUT: u32 = 15;
const BESIDE_THEIR_BOOKS: u32 = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Agreement {
    Same,
    Perhaps,
    Unknown,
    Different,
}

pub(crate) fn split(authors: &[String]) -> Vec<String> {
    let texts = authors.iter().map(String::as_str).collect::<Vec<_>>();
    let found = people(&texts);
    if found.sure { found.names } else { Vec::new() }
}

fn given(a: &[Given], b: &[Given]) -> Option<u32> {
    let mut shortened = Vec::new();
    for pair in a.iter().zip(b) {
        shortened.push(match pair {
            (a, b) if a == b => false,
            (Given::Full(full), Given::Initial(initial)) | (Given::Initial(initial), Given::Full(full))
                if full.starts_with(*initial) =>
            {
                true
            }
            _ => return None,
        });
    }
    let one_initial = |side: &[Given]| matches!(side, [Given::Initial(_)]);
    Some(if a.is_empty() && b.is_empty() {
        SAME
    } else if a.is_empty() || b.is_empty() {
        SURNAME_ONLY
    } else if shortened.first() == Some(&true) || one_initial(a) || one_initial(b) {
        INITIAL
    } else if a.len() != b.len() {
        MIDDLE_LEFT_OUT
    } else if shortened.contains(&true) {
        SHORTENED
    } else {
        SAME
    })
}

fn alike(a: &Parts, b: &Parts) -> Option<u32> {
    if a.surname.is_empty() || a.surname != b.surname {
        return None;
    }
    let suffix = match (&a.suffix, &b.suffix) {
        (Some(a), Some(b)) if a != b => return None,
        (Some(_), None) | (None, Some(_)) => SUFFIX_LEFT_OUT,
        _ => 0,
    };
    Some(given(&a.given, &b.given)?.saturating_sub(suffix))
}

pub(crate) struct Spelled {
    folded: String,
    pub(crate) parts: Parts,
    pub(crate) words: Vec<String>,
}

impl Spelled {
    pub(crate) fn new(name: &str) -> Self {
        let folded = fold(name);
        let mut words = folded.split(' ').map(str::to_owned).collect::<Vec<_>>();
        words.sort_unstable();
        Self {
            folded,
            parts: parts(name),
            words,
        }
    }

    pub(crate) fn compare(&self, other: &Self) -> u32 {
        if self.folded == other.folded {
            return SAME;
        }
        let close = alike(&self.parts, &other.parts).unwrap_or_default();
        if self.words.len() > 1 && self.words == other.words {
            close.max(TURNED_AROUND)
        } else {
            close
        }
    }
}

pub(crate) fn compare(a: &str, b: &str) -> u32 {
    Spelled::new(a).compare(&Spelled::new(b))
}

pub(crate) fn agreement(a: &[String], b: &[String]) -> Agreement {
    if a.is_empty() || b.is_empty() {
        return Agreement::Unknown;
    }
    let spelled = |names: &[String]| names.iter().map(|name| Spelled::new(name)).collect::<Vec<_>>();
    let (a, b) = (spelled(a), spelled(b));
    let best = a.iter().flat_map(|a| b.iter().map(|b| a.compare(b))).max();
    match best.unwrap_or_default() {
        SHORTENED.. => Agreement::Same,
        INITIAL.. => Agreement::Perhaps,
        _ => Agreement::Different,
    }
}

pub(super) fn credits(authors: &[String], renamed: &[Renamed]) -> Vec<String> {
    let mut names = split(authors);
    if names.is_empty() {
        return authors.to_vec();
    }
    for name in &mut names {
        if let Some(found) = renamed.iter().find(|renamed| renamed.from == *name) {
            name.clone_from(&found.to);
        }
    }
    names
}

struct Person {
    key: String,
    name: String,
    books: usize,
    near: bool,
}

fn known(new: &NewBook, shelf: &Shelf, near: impl Fn(&ShelfBook) -> bool) -> Vec<Person> {
    let mut spellings: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    let mut beside = BTreeSet::new();
    for book in others(new, shelf) {
        for name in split(&book.authors) {
            let key = filed(&name).key;
            if near(book) {
                beside.insert(key.clone());
            }
            *spellings.entry(key).or_default().entry(name).or_default() += 1;
        }
    }
    spellings
        .into_iter()
        .filter_map(|(key, spelled)| {
            let books = spelled.values().sum();
            let usual = |(name, books): &(String, usize)| (*books, !name.contains(','));
            let name = spelled.into_iter().rev().max_by_key(usual)?.0;
            Some(Person {
                near: beside.contains(&key),
                key,
                name,
                books,
            })
        })
        .collect()
}

pub(super) fn find(
    new: &NewBook,
    shelf: &Shelf,
    edition: Option<&Candidate>,
    series: Option<&Joined>,
    refused: &Refused,
) -> Vec<(String, Verdict)> {
    let mut known = known(new, shelf, |book| {
        edition.is_some_and(|edition| edition.id == book.id)
            || series.is_some_and(|joined| book.series.as_ref() == Some(&joined.series.id))
    });
    known.retain(|person| !refused.contains(&(About::Author, person.name.clone())));
    split(&new.authors)
        .into_iter()
        .map(|name| {
            let key = filed(&name).key;
            let verdict = match known.iter().find(|person| person.key == key) {
                Some(person) => Verdict::Sure(candidate(SAME, person)),
                None => settle(
                    known
                        .iter()
                        .map(|person| candidate(near(&name, person), person))
                        .collect(),
                ),
            };
            (name, verdict)
        })
        .collect()
}

fn near(name: &str, person: &Person) -> u32 {
    let alike = compare(name, &person.name);
    if person.near && alike >= INITIAL {
        (alike + BESIDE_THEIR_BOOKS).min(SAME)
    } else {
        alike
    }
}

fn candidate(score: u32, person: &Person) -> Candidate {
    Candidate {
        id: person.name.clone(),
        name: person.name.clone(),
        books: person.books,
        score,
        why: vec![Why::Name],
        ..Candidate::default()
    }
}
