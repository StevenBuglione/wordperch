use std::collections::HashSet;

use super::ahead::{Word, owner, words};

const TITLES: [&str; 58] = [
    "mr",
    "mrs",
    "ms",
    "miss",
    "mister",
    "missus",
    "master",
    "mistress",
    "sir",
    "madam",
    "madame",
    "mme",
    "mlle",
    "dr",
    "doctor",
    "prof",
    "professor",
    "lord",
    "lady",
    "king",
    "queen",
    "prince",
    "princess",
    "duke",
    "duchess",
    "count",
    "countess",
    "baron",
    "baroness",
    "emperor",
    "empress",
    "captain",
    "capt",
    "colonel",
    "col",
    "general",
    "gen",
    "major",
    "lieutenant",
    "lt",
    "sergeant",
    "sgt",
    "judge",
    "bishop",
    "widow",
    "herr",
    "frau",
    "fräulein",
    "graf",
    "gräfin",
    "señor",
    "señora",
    "señorita",
    "sr",
    "sra",
    "srta",
    "don",
    "doña",
];
const BESIDE: [&str; 6] = ["and", "und", "y", "et", "e", "&"];
const SHORT: usize = 5;

#[derive(Debug, Clone)]
struct Chain {
    at: usize,
    opens: bool,
    words: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Forms {
    pairs: HashSet<(String, String)>,
    names: HashSet<String>,
    small: HashSet<String>,
}

fn title(word: &str) -> bool {
    TITLES.contains(&word)
}

pub(super) fn untitled(name: &str) -> &str {
    let titled = name.split_once(char::is_whitespace);
    let rest = titled.filter(|(first, _)| title(&first.trim_end_matches('.').to_lowercase()));
    rest.map_or(name, |(_, rest)| rest.trim_start())
}

pub(super) fn shortened(before: &str) -> bool {
    let word = before.rsplit(|c: char| !c.is_alphabetic()).next().unwrap_or_default();
    word.chars().count() <= SHORT && title(&word.to_lowercase())
}

fn capital(word: &str) -> bool {
    word.starts_with(char::is_uppercase)
}

fn spaced(gap: &str) -> bool {
    !gap.is_empty() && gap.chars().all(|c| matches!(c, '\t' | '\n' | '\r' | ' ' | '\u{a0}'))
}

fn together(text: &str, before: Word<'_>, after: Word<'_>) -> bool {
    let end = before.byte + before.said.len();
    let gap = text.get(end..after.byte).unwrap_or_default();
    let short = || shortened(before.said);
    let whole = owner(before.said) == before.said;
    whole
        && match gap.strip_prefix('.') {
            Some(rest) => spaced(rest) && short(),
            None => spaced(gap),
        }
}

fn chains(text: &str, found: &[Word<'_>]) -> Vec<Chain> {
    let mut out: Vec<Chain> = Vec::new();
    let mut before: Option<Word<'_>> = None;
    for (at, &word) in found.iter().enumerate() {
        let last = before.replace(word);
        if !capital(word.said) {
            continue;
        }
        let near = last.is_some_and(|last| capital(last.said) && together(text, last, word));
        let lower = owner(word.said).to_lowercase();
        match out
            .last_mut()
            .filter(|chain| near && chain.at + chain.words.len() == at)
        {
            Some(chain) => chain.words.push(lower),
            None => out.push(Chain {
                at,
                opens: word.opens,
                words: vec![lower],
            }),
        }
    }
    let shared = couples(found, &out);
    out.extend(shared);
    out
}

fn couples(found: &[Word<'_>], all: &[Chain]) -> Vec<Chain> {
    let beside = |at: usize| {
        found
            .get(at)
            .is_some_and(|word| BESIDE.contains(&word.said.to_lowercase().as_str()))
    };
    all.windows(2)
        .filter_map(|two| {
            let [one, other] = two else { return None };
            let (first, second) = (one.words.last()?, other.words.first()?);
            let next = one.at + one.words.len();
            let couple = title(first) && title(second) && beside(next) && other.at == next + 1;
            couple.then(|| Chain {
                at: one.at,
                opens: false,
                words: std::iter::once(first)
                    .chain(other.words.iter().skip(1))
                    .cloned()
                    .collect(),
            })
        })
        .collect()
}

fn pairs(words: &[String]) -> impl Iterator<Item = (String, String)> {
    words.iter().enumerate().flat_map(|(at, first)| {
        let rest = words.iter().skip(at + 1);
        let reach = if title(first) { words.len() } else { 1 };
        rest.take(reach).map(|second| (first.clone(), second.clone()))
    })
}

impl Forms {
    pub(super) fn add(&mut self, text: &str, found: &[Word<'_>]) {
        for word in found.iter().filter(|word| !capital(word.said)) {
            self.met_small(owner(word.said));
        }
        for chain in chains(text, found) {
            let alone = chain.opens && chain.words.len() == 1;
            self.names.extend(chain.words.iter().skip(usize::from(alone)).cloned());
            self.pairs.extend(pairs(&chain.words));
        }
    }

    fn met_small(&mut self, word: &str) {
        if !self.small.contains(word) {
            self.small.insert(word.to_lowercase());
        }
    }

    fn name(&self, word: &str) -> bool {
        !title(word) && self.names.contains(word) && !self.small.contains(word)
    }

    fn pair(&self, first: &str, second: &str) -> bool {
        self.pairs.contains(&(first.to_owned(), second.to_owned()))
    }

    pub(super) fn has(&self, form: &[String]) -> bool {
        form.windows(2)
            .all(|two| matches!(two, [first, second] if self.pair(first, second)))
    }

    pub(super) fn unmet(&self, text: &str, nouns: bool) -> Option<Vec<String>> {
        chains(text, &words(text)).into_iter().find_map(|chain| {
            let mut parts = chain.words.iter().enumerate();
            parts.find_map(|(at, first)| self.new_after(first, chain.words.get(at + 1..)?, nouns))
        })
    }

    fn new_after(&self, first: &str, rest: &[String], nouns: bool) -> Option<Vec<String>> {
        let next = rest.first()?;
        let new = if title(first) {
            !rest.iter().any(|second| self.pair(first, second))
        } else {
            !nouns && self.name(first) && self.name(next) && !self.pair(first, next)
        };
        let last = if title(first) { rest.last()? } else { next };
        new.then(|| vec![first.to_owned(), last.clone()])
    }
}

#[cfg(test)]
#[path = "forms/tests.rs"]
mod tests;
