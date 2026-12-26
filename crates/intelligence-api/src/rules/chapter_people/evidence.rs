use std::collections::HashMap;

use super::line::{quoted, subject};
use super::{MEN, Told, WOMEN, YOUNG, clear_of, named_politely, title};
use crate::rules::ask::sentences;
use crate::rules::scope::Passage;
use crate::rules::test_me::people::{Name, names_in, word_end};
use crate::rules::test_me::voice::spoken;
use crate::rules::text::{any_of, is, is_letter, is_upper, string, words};

const PRONOUNS: usize = 2;
const CLEARLY: usize = 4;
const OFTEN: usize = 10;
const CITED: usize = 2;
const HERS: &[&str] = &["she", "her", "hers", "herself"];
const HIS: &[&str] = &["he", "him", "his", "himself"];
const HER_KIN: &[&str] = &["daughter", "sister", "wife", "mother", "aunt", "niece"];
const HIS_KIN: &[&str] = &["son", "brother", "husband", "father", "uncle", "nephew"];
const CHILD: &[&str] = &["daughter", "son", "niece", "nephew"];
const PARENT: &[&str] = &["mamma", "mama", "papa", "mother", "father"];
const JOINED: &[&str] = &["De", "Van", "Von", "Du", "La", "Le"];
const HAS: &[&str] = &["has", "had"];
const CITING: &[&str] = &[
    "remarks",
    "remarked",
    "observes",
    "observed",
    "shows",
    "shown",
    "believes",
    "believed",
    "insists",
    "insisted",
    "thinks",
    "thought",
    "argues",
    "argued",
    "concludes",
    "concluded",
    "states",
    "stated",
    "asserts",
    "asserted",
    "suggests",
    "suggested",
    "supposes",
    "supposed",
    "says",
    "said",
    "informs",
    "informed",
    "expresses",
    "doubts",
    "doubted",
];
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

pub(super) fn a_persons_title(name: &Name) -> bool {
    named_politely(name) || title(name).is_some_and(|one| RANKS.contains(&one))
}

fn plain(word: &[u16]) -> &[u16] {
    let end = word.iter().position(|&unit| !is_letter(unit.into()));
    word.get(..end.unwrap_or(word.len())).unwrap_or_default()
}

fn hers(word: &[u16]) -> Option<bool> {
    let of = |all: &[&str]| all.iter().any(|one| is(word, one));
    (of(HERS) || of(HIS)).then(|| of(HERS))
}

fn any(word: &[u16], of: &[&str]) -> bool {
    of.iter().any(|one| is(word, one))
}

fn before(text: &[u16], start: usize) -> &[u16] {
    let end = start.saturating_sub(1);
    let end = if text.get(end.wrapping_sub(1)) == Some(&0x2C) {
        end - 1
    } else {
        end
    };
    let head = text.get(..end).unwrap_or_default();
    let from = head
        .iter()
        .rposition(|&unit| !is_letter(unit.into()))
        .map_or(0, |at| at + 1);
    head.get(from..).unwrap_or_default()
}

fn calls_a_parent(text: &[u16], (from, to): (usize, usize)) -> bool {
    let said = text.get(from..to).unwrap_or_default();
    let commas = said.iter().enumerate().filter(|&(_, &unit)| unit == 0x2C);
    commas.map(|(at, _)| at + 2).any(|start| {
        let end = word_end(said, start);
        let stops = said.get(end).is_none_or(|&unit| any_of(",.!?;”\"")(unit));
        stops && any(said.get(start..end).unwrap_or_default(), PARENT)
    })
}

fn spoken_to(text: &[u16], said: (usize, usize)) -> Option<(String, Name)> {
    let line = text.get(said.0..said.1)?;
    let mut called = names_in(line).into_iter().filter(|(start, met)| {
        let comma = |at: Option<usize>| at.and_then(|at| line.get(at)) == Some(&0x2C);
        let opens = *start == 0 || comma(start.checked_sub(2));
        !met.name.titled && met.name.words.len() == 1 && opens && comma(Some(met.end))
    });
    let (_, called) = called.next()?;
    let rest = text.get(said.1..)?;
    let next = rest.iter().position(|&unit| unit == 0x201C).unwrap_or(rest.len());
    let rest = rest.get(..next)?;
    let (from, to) = sentences(rest).into_iter().next()?;
    let tag = rest.get(from..to)?;
    let to = names_in(tag).into_iter().find(|(start, met)| {
        let to = start.checked_sub(4).and_then(|at| tag.get(at..*start));
        met.name.titled && to.is_some_and(|to| is(to, " to "))
    });
    let (_, to) = to?;
    Some((called.name.words.into_iter().next()?, to.name))
}

fn after_saint(text: &[u16], start: usize) -> bool {
    let head = text.get(..start).unwrap_or_default();
    head.len() >= 4 && head.ends_with(&[0x53, 0x74, 0x2E, 0x20])
}

fn an_initial(text: &[u16], start: usize) -> bool {
    let Some([.., letter, 0x2E, 0x20]) = text.get(..start) else {
        return false;
    };
    let alone = start < 4 || text.get(start - 4).is_some_and(|&unit| any_of(" (“—\n")(unit));
    alone && is_upper((*letter).into())
}

fn cites(text: &[u16], end: usize) -> bool {
    let word = |from: usize| {
        let stop = word_end(text, from);
        (text.get(from.wrapping_sub(1)) == Some(&0x20)).then(|| (text.get(from..stop).unwrap_or_default(), stop))
    };
    let Some((mut one, mut stop)) = word(end + 1) else {
        return false;
    };
    let helped = any(one, HAS);
    for _ in 0..2 {
        let passes = any(one, HAS) || (helped && one.len() > 3 && one.ends_with(&[0x6C, 0x79]));
        let Some(next) = word(stop + 1).filter(|_| passes) else {
            break;
        };
        (one, stop) = next;
    }
    any(one, CITING)
}

impl Told {
    pub(super) fn weigh(&mut self, passage: &Passage) {
        let text = passage.text.as_slice();
        let lines = spoken(0, text);
        for (called, name) in lines.iter().filter_map(|one| spoken_to(text, one.said)) {
            let title = title(&name).unwrap_or_default().to_owned();
            self.styled.entry(called.clone()).or_default().insert(title);
            self.same.insert((called, name));
        }
        let to_a_parent = lines
            .into_iter()
            .filter(|one| !one.by.titled && one.by.words.len() == 1 && calls_a_parent(text, one.said));
        self.children
            .extend(to_a_parent.filter_map(|one| one.by.words.into_iter().next()));
        let quotes = quoted(text);
        let names = names_in(text);
        for (start, met) in &names {
            *self.times.entry(met.name.clone().not_owning()).or_default() += 1;
            self.kin(text, *start, &met.name);
            if clear_of(&quotes, (*start, met.end)) && cites(text, met.end) {
                self.acted(&met.name);
                *self.did.entry(met.name.clone()).or_default() += 1;
            }
        }
        let mut last: Option<Name> = None;
        for (from, to) in sentences(text) {
            let one = text.get(from..to).unwrap_or_default();
            if !clear_of(&quotes, (from, to)) {
                last = None;
                continue;
            }
            let opens = words(one).into_iter().next().map(plain).and_then(hers);
            let alone = names_in(one).len() == 1;
            if let (Some(her), Some(name)) = (opens, last.take()) {
                self.count(name, her);
            }
            last = subject(one).map(|found| found.name).filter(|_| alone);
            let own = words(one).into_iter().map(plain).find_map(hers);
            if let (Some(her), Some(name)) = (own, last.clone()) {
                self.count(name, her);
            }
        }
    }

    fn count(&mut self, name: Name, her: bool) {
        let of = if her { &mut self.women } else { &mut self.men };
        *of.entry(name).or_default() += 1;
    }

    fn kin(&mut self, text: &[u16], start: usize, name: &Name) {
        let Some(first) = name.words.first().filter(|_| !name.titled) else {
            return;
        };
        if after_saint(text, start) {
            self.pieces.insert(first.clone());
        }
        if an_initial(text, start) {
            *self.initialled.entry(first.clone()).or_default() += 1;
        }
        let word = before(text, start);
        let (her, his) = (any(word, HER_KIN), any(word, HIS_KIN));
        if (her || his) && name.words.len() == 1 && !name.owns() {
            self.count(name.clone(), her);
            self.count(name.clone(), her);
        }
        if any(word, CHILD) {
            self.children.insert(string(word_of(text, start)));
        }
    }

    pub(super) fn a_woman(&self, name: &Name) -> Option<bool> {
        if let Some(title) = title(name).filter(|title| MEN.contains(title) || WOMEN.contains(title)) {
            return Some(WOMEN.contains(&title));
        }
        let count = |of: &HashMap<Name, usize>| of.get(name).copied().unwrap_or_default();
        let (hers, his) = (count(&self.women), count(&self.men));
        let clear = |more: usize, less: usize| more >= PRONOUNS && more >= less * CLEARLY;
        (clear(hers, his) || clear(his, hers)).then_some(hers > his)
    }

    pub(super) fn a_child(&self, name: &Name) -> bool {
        let [word] = name.words.as_slice() else {
            return false;
        };
        if name.titled {
            return false;
        }
        let styled = self.styled.get(word);
        let young = styled.is_some_and(|styles| styles.iter().all(|one| YOUNG.contains(&one.as_str())));
        young || self.children.contains(word)
    }

    pub(super) fn same_person(&self, called: &Name, titled: &Name) -> bool {
        let word = called.words.first().filter(|_| !called.titled);
        word.is_some_and(|word| self.same.contains(&(word.clone(), titled.clone())))
    }

    pub(super) fn a_piece(&self, name: &Name) -> bool {
        !name.titled && name.words.first().is_some_and(|word| self.pieces.contains(word))
    }

    pub(super) fn joined(&self, name: Name) -> Name {
        let [word] = name.words.as_slice() else {
            return name;
        };
        let pair = |join: &&&str| self.whole.contains(&((**join).to_owned(), word.clone()));
        let Some(join) = JOINED.iter().find(pair).filter(|_| !name.titled) else {
            return name;
        };
        Name {
            shown: format!("{join} {word}"),
            words: vec![(*join).to_owned(), word.clone()],
            titled: false,
        }
    }

    pub(super) fn ranked(&self, word: &str) -> Option<Name> {
        let mut titles = self.styled.get(word).filter(|_| !self.given.contains(word))?.iter();
        let title = titles.next().filter(|_| titles.next().is_none())?;
        let one = Name {
            shown: format!("{title} {word}"),
            words: vec![word.to_owned()],
            titled: true,
        };
        let man = title.as_str() != "Dr" && RANKS.contains(&title.as_str());
        (man && self.a_person(&one)).then_some(one)
    }

    pub(super) fn proven(&self, name: &Name) -> bool {
        let often = self.times.get(name).is_some_and(|&times| times >= OFTEN);
        let letters = name.words.iter().all(|word| word.chars().count() < 2);
        if !often || letters {
            return false;
        }
        if name.titled {
            return a_persons_title(name);
        }
        let cited = name.words.first().and_then(|word| self.initialled.get(word));
        cited.is_some_and(|&times| times >= CITED) && self.named_within(name)
    }
}

fn word_of(text: &[u16], start: usize) -> &[u16] {
    text.get(start..word_end(text, start)).unwrap_or_default()
}
