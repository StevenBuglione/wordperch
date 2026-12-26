use std::collections::{HashMap, HashSet};

use super::super::scope::Passage;
use super::super::text::{is, is_letter, is_lower, is_upper, string};

const TITLES: &[&str] = &[
    "Mr",
    "Mrs",
    "Ms",
    "Miss",
    "Master",
    "Mister",
    "Madame",
    "Monsieur",
    "Sir",
    "Lady",
    "Lord",
    "Dr",
    "Doctor",
    "Prof",
    "Professor",
    "Captain",
    "Colonel",
    "Major",
    "General",
    "Sergeant",
    "Lieutenant",
    "Inspector",
    "Father",
    "Mother",
    "Brother",
    "Sister",
    "Uncle",
    "Aunt",
    "King",
    "Queen",
    "Prince",
    "Princess",
    "Count",
    "Countess",
    "Duke",
    "Duchess",
    "Judge",
    "Reverend",
    "Rev",
    "St",
];

const NOBODY: &[&str] = &[
    "I", "He", "She", "It", "They", "We", "You", "The", "A", "An", "And", "But", "Then", "Papa", "Mamma", "Mama",
    "Mum", "Mom", "Dad", "Daddy", "Mummy", "Mommy", "Grandma", "Grandpa", "God", "Everyone", "Someone", "Nobody",
    "One",
];

const JOINING: &[&str] = &["de", "van", "von", "of"];
const LONGEST: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(in crate::rules) struct Name {
    pub(in crate::rules) shown: String,
    pub(in crate::rules) words: Vec<String>,
    pub(in crate::rules) titled: bool,
}

impl Name {
    pub(in crate::rules) fn owns(&self) -> bool {
        self.words.last().is_some_and(|word| owned(word))
    }

    pub(in crate::rules) fn not_owning(mut self) -> Self {
        if let Some(last) = self.words.last_mut().filter(|word| owned(word)) {
            let plain = bare(last).to_owned();
            self.shown.truncate(self.shown.len() - (last.len() - plain.len()));
            *last = plain;
        }
        self
    }

    pub(in crate::rules) fn first(&self) -> Option<Self> {
        let word = self.words.first()?;
        let end = self.shown.find(word.as_str())? + word.len();
        Some(Self {
            shown: self.shown.get(..end)?.to_owned(),
            words: vec![word.clone()],
            titled: self.titled,
        })
    }
}

#[derive(Debug, Clone)]
pub(in crate::rules) struct Met {
    pub(in crate::rules) name: Name,
    pub(in crate::rules) end: usize,
}

pub(in crate::rules) fn word_end(text: &[u16], from: usize) -> usize {
    let mut end = from;
    while let Some(&unit) = text.get(end) {
        let inner =
            matches!(unit, 0x27 | 0x2019 | 0x2D) && text.get(end + 1).is_some_and(|&next| is_letter(next.into()));
        if !is_letter(unit.into()) && !inner {
            break;
        }
        end += 1;
    }
    end
}

fn starts_name(text: &[u16], at: usize) -> bool {
    text.get(at).is_some_and(|&unit| is_upper(unit.into()))
        && text
            .get(at + 1)
            .is_some_and(|&unit| is_lower(unit.into()) || unit == 0x27 || unit == 0x2019 || unit == 0x2E)
}

fn owned(word: &str) -> bool {
    word.ends_with("'s") || word.ends_with("’s")
}

fn is_lowered(word: &[u16]) -> bool {
    is(word, "de") || is(word, "De")
}

fn title_end(text: &[u16], start: usize) -> Option<usize> {
    let stop = word_end(text, start);
    let word = text.get(start..stop)?;
    let known = TITLES.iter().any(|title| is(word, title));
    known.then_some(stop + usize::from(text.get(stop) == Some(&0x2E)))
}

pub(in crate::rules) fn name_at(text: &[u16], start: usize) -> Option<Met> {
    let title = title_end(text, start);
    let spaced = |end: usize| text.get(end) == Some(&0x20);
    let mut at = match title {
        Some(end) => spaced(end).then_some(end + 1)?,
        None => start,
    };
    let (mut words, mut end) = (Vec::new(), at);
    while words.len() < LONGEST {
        let stop = word_end(text, at);
        let word = text.get(at..stop)?;
        let small = words.is_empty() && title.is_some() && is_lowered(word);
        let joins = (small || !words.is_empty() && JOINING.iter().any(|small| is(word, small)))
            && spaced(stop)
            && starts_name(text, stop + 1);
        if starts_name(text, at) && !(small && joins) {
            words.push(string(word));
        } else if !joins {
            break;
        }
        end = stop;
        if words.last().is_some_and(|word| owned(word)) || !spaced(end) {
            break;
        }
        at = end + 1;
    }
    let first = words.first()?;
    if NOBODY.contains(&first.as_str()) {
        return None;
    }
    let shown = string(text.get(start..end)?);
    Some(Met {
        name: Name {
            shown: if title.is_some() {
                shown.replacen(" De ", " de ", 1)
            } else {
                shown
            },
            words,
            titled: title.is_some(),
        },
        end,
    })
}

pub(in crate::rules) fn names_in(text: &[u16]) -> Vec<(usize, Met)> {
    let (mut out, mut at) = (Vec::new(), 0);
    while at < text.len() {
        if !text.get(at).is_some_and(|&unit| is_letter(unit.into())) {
            at += 1;
            continue;
        }
        let met = starts_name(text, at).then(|| name_at(text, at)).flatten();
        let end = met.as_ref().map_or_else(|| word_end(text, at), |met| met.end);
        if let Some(met) = met {
            out.push((at, met));
        }
        at = end.max(at + 1);
    }
    out
}

#[derive(Debug, Default)]
pub(in crate::rules) struct People {
    together: HashSet<(String, String)>,
    chapters: HashMap<String, HashSet<i32>>,
}

impl People {
    pub(in crate::rules) fn new(passages: &[Passage]) -> Self {
        let mut people = Self::default();
        for passage in passages {
            for (_, met) in names_in(&passage.text) {
                people.meet(passage.chapter, &met.name);
            }
        }
        people
    }

    fn meet(&mut self, chapter: i32, name: &Name) {
        let words: Vec<String> = name.words.iter().map(|word| bare(word).to_owned()).collect();
        let mut left = words.as_slice();
        while let Some((word, rest)) = left.split_first() {
            let pairs = rest.iter().map(|other| (word.clone(), other.clone()));
            self.together.extend(pairs);
            self.chapters.entry(word.clone()).or_default().insert(chapter);
            left = rest;
        }
    }

    pub(in crate::rules) fn chapters(&self, word: &str) -> usize {
        self.chapters.get(bare(word)).map_or(0, HashSet::len)
    }

    pub(in crate::rules) fn may_be_one(&self, a: &Name, b: &Name) -> bool {
        a.words.iter().any(|one| {
            b.words.iter().any(|two| {
                let pair = |x: &str, y: &str| self.together.contains(&(x.to_owned(), y.to_owned()));
                one == two || pair(one, two) || pair(two, one)
            })
        })
    }
}

fn bare(word: &str) -> &str {
    word.strip_suffix("'s")
        .or_else(|| word.strip_suffix("’s"))
        .unwrap_or(word)
}
