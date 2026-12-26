use std::collections::{HashMap, HashSet};

use serde::Serialize;

use super::ask::sentences;
use super::names::not_name;
use super::numbers::{Numbers, in_paragraphs};
use super::scope::{Passage, Scope};
use super::test_me::people::{Name, names_in};
use super::test_me::voice::spoken;
use super::text::{any_of, int, is, is_letter, string, trim_end, words};
use line::{Line, quoted, subject};

pub(super) mod cast;
mod line;
#[cfg(test)]
mod tests;

const MOST: usize = 8;
const FEWEST_SPEAKERS: usize = 2;
const FEWEST_LINES: usize = 8;
const FEWEST_DEEDS: usize = 2;
const APART: usize = 2;
const ANSWERS: usize = 2;
const PRONOUNS: usize = 2;
const CLEARLY: usize = 4;
const HERS: &[&str] = &["she", "her", "hers", "herself"];
const HIS: &[&str] = &["he", "him", "his", "himself"];
const OPENING: &str = "“‘\"'«—:";
const PLACES: &[&str] = &["St"];
const MEN: &[&str] = &["Mr", "Mister", "Sir", "Master", "Lord", "Monsieur"];
const YOUNG: &[&str] = &["Miss", "Master"];
const WOMEN: &[&str] = &["Mrs", "Miss", "Ms", "Lady", "Madame"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Known {
    Known,
    Nobody,
    Unsure,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Seen {
    pub name: String,
    pub quote: String,
    pub href: String,
    pub start: i32,
    pub end: i32,
    pub here: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChapterPeople {
    pub state: Known,
    pub people: Vec<Seen>,
}

impl From<Known> for ChapterPeople {
    fn from(state: Known) -> Self {
        Self {
            state,
            people: Vec::new(),
        }
    }
}

#[derive(Debug, Default)]
struct Told {
    said: HashMap<Name, usize>,
    did: HashMap<Name, usize>,
    capital: HashSet<String>,
    together: HashMap<(Name, Name), usize>,
    answered: HashMap<(Name, Name), usize>,
    whole: HashSet<(String, String)>,
    styled: HashMap<String, HashSet<String>>,
    women: HashMap<Name, usize>,
    men: HashMap<Name, usize>,
}

#[derive(Debug)]
struct Present {
    name: Name,
    times: usize,
}

fn title(name: &Name) -> Option<&str> {
    let first = name.shown.split([' ', '.']).next()?;
    name.titled.then_some(first)
}

fn named_politely(name: &Name) -> bool {
    title(name).is_some_and(|title| title == "Dr" || MEN.contains(&title) || WOMEN.contains(&title))
}

fn count_pairs(pairs: &mut HashMap<(Name, Name), usize>, names: &HashSet<Name>) {
    let both = names
        .iter()
        .flat_map(|one| names.iter().map(move |other| (one.clone(), other.clone())));
    for pair in both.filter(|(one, other)| one != other) {
        *pairs.entry(pair).or_default() += 1;
    }
}

impl Told {
    fn new(passages: &[Passage]) -> Self {
        let mut told = Self::default();
        let mut last: Vec<Name> = Vec::new();
        for (at, passage) in passages.iter().enumerate() {
            let voices = told.hear(at, passage);
            if let ([one], [other]) = (last.as_slice(), voices.as_slice()) {
                count_pairs(&mut told.answered, &HashSet::from([one.clone(), other.clone()]));
            }
            last = voices;
        }
        told
    }

    fn hear(&mut self, at: usize, passage: &Passage) -> Vec<Name> {
        let mut voices = Vec::new();
        for one in spoken(at, &passage.text) {
            if !voices.contains(&one.by) {
                voices.push(one.by.clone());
            }
            *self.said.entry(one.by).or_default() += 1;
        }
        let quotes = quoted(&passage.text);
        for (from, to) in sentences(&passage.text) {
            let text = passage.text.get(from..to).unwrap_or_default();
            let names = names_in(text);
            for (start, met) in &names {
                self.meet(text, *start, &met.name);
            }
            if !clear_of(&quotes, (from, to)) {
                continue;
            }
            if let Some(found) = subject(text).filter(|_| names.len() == 1) {
                self.pronoun(found.name, text);
            }
            if let Some(found) = subject(text).filter(|found| found.human || named_politely(&found.name)) {
                *self.did.entry(found.name).or_default() += 1;
            }
            let names = names.into_iter().map(|(_, met)| met.name);
            count_pairs(&mut self.together, &names.collect());
        }
        voices
    }

    fn meet(&mut self, text: &[u16], start: usize, name: &Name) {
        let before = text.get(..start).map(trim_end).and_then(<[u16]>::last);
        if before.is_some_and(|&unit| !any_of(OPENING)(unit)) && !name.titled {
            self.capital.extend(name.words.iter().cloned());
        }
        if let (Some(title), [first, ..]) = (title(name), name.words.as_slice()) {
            let styles = self.styled.entry(first.trim_end_matches("’s").to_owned()).or_default();
            styles.insert(title.to_owned());
        }
        if let [first, .., last] = name.words.as_slice() {
            self.whole.insert((first.clone(), last.clone()));
        }
    }

    fn pronoun(&mut self, name: Name, text: &[u16]) {
        let mut plain = words(text).into_iter().filter_map(|word| {
            let end = word.iter().position(|&unit| !is_letter(unit.into()));
            word.get(..end.unwrap_or(word.len()))
        });
        let first = plain.find_map(|word| {
            let of = |all: &[&str]| all.iter().any(|one| is(word, one));
            (of(HERS) || of(HIS)).then(|| of(HERS))
        });
        match first {
            Some(true) => *self.women.entry(name).or_default() += 1,
            Some(false) => *self.men.entry(name).or_default() += 1,
            None => {}
        }
    }

    fn a_woman(&self, name: &Name) -> Option<bool> {
        if let Some(title) = title(name).filter(|title| MEN.contains(title) || WOMEN.contains(title)) {
            return Some(WOMEN.contains(&title));
        }
        let count = |of: &HashMap<Name, usize>| of.get(name).copied().unwrap_or_default();
        let (hers, his) = (count(&self.women), count(&self.men));
        let clear = |more: usize, less: usize| more >= PRONOUNS && more >= less * CLEARLY;
        (clear(hers, his) || clear(his, hers)).then_some(hers > his)
    }

    fn a_story(&self) -> bool {
        let speakers = self.said.values().filter(|&&lines| lines >= 2).count();
        speakers >= FEWEST_SPEAKERS && self.said.values().sum::<usize>() >= FEWEST_LINES
    }

    fn deeds(&self, name: &Name) -> usize {
        let count = |of: &HashMap<Name, usize>| of.get(name).copied().unwrap_or_default();
        count(&self.said) + count(&self.did)
    }

    fn whose(&self, name: Name) -> Name {
        let [word] = name.words.as_slice() else {
            return name;
        };
        if name.titled {
            return name;
        }
        let known = self.said.keys().chain(self.did.keys());
        let mut men = known.filter(|one| title(one) == Some("Mr") && one.words.as_slice() == [word.as_str()]);
        match men.next() {
            Some(man) if !self.apart(&name, man) => man.clone(),
            _ => name,
        }
    }

    fn a_person(&self, name: &Name) -> bool {
        match title(name) {
            Some(title) => self.deeds(name) >= if PLACES.contains(&title) { FEWEST_DEEDS } else { 1 },
            None => {
                self.deeds(name) >= FEWEST_DEEDS
                    && name
                        .words
                        .iter()
                        .all(|word| !not_name(word) && self.capital.contains(word))
            }
        }
    }

    fn apart(&self, a: &Name, b: &Name) -> bool {
        let pair = (a.clone(), b.clone());
        self.together.get(&pair).is_some_and(|&times| times >= APART)
            || self.answered.get(&pair).is_some_and(|&times| times >= ANSWERS)
    }

    fn only_young(&self, name: &Name) -> bool {
        let [word] = name.words.as_slice() else {
            return false;
        };
        let styles = self.styled.get(word).filter(|_| !name.titled);
        styles.is_some_and(|styles| styles.iter().all(|one| YOUNG.contains(&one.as_str())))
    }

    fn may_be_one(&self, a: &Name, b: &Name) -> bool {
        let grown = |name: &Name| title(name).is_some_and(|title| !YOUNG.contains(&title));
        if (self.only_young(a) && grown(b)) || (self.only_young(b) && grown(a)) {
            return false;
        }
        if let (Some(one), Some(two)) = (self.a_woman(a), self.a_woman(b))
            && one != two
        {
            return false;
        }
        let shared = a.words.iter().any(|word| b.words.contains(word));
        if let (Some(one), Some(two)) = (title(a), title(b)) {
            let split = |x: &str, y: &str| MEN.contains(&x) && WOMEN.contains(&y);
            let differ = split(one, two) || split(two, one) || (one != two && WOMEN.contains(&one));
            return shared && !differ;
        }
        let linked = a.words.iter().any(|one| {
            b.words.iter().any(|two| {
                self.whole.contains(&(one.clone(), two.clone())) || self.whole.contains(&(two.clone(), one.clone()))
            })
        });
        let young = [a, b].into_iter().filter_map(title).any(|title| YOUNG.contains(&title));
        (shared || linked) && ((young && !shared) || !self.apart(a, b))
    }
}

fn present(told: &Told, here: &[(usize, &Passage)]) -> Vec<Present> {
    let mut found: Vec<Present> = Vec::new();
    for &(at, passage) in here {
        let quotes = quoted(&passage.text);
        let voices = spoken(at, &passage.text).into_iter().map(|one| one.by);
        let mut acts: Vec<Name> = voices.map(|name| told.whose(name)).collect();
        let plain = sentences(&passage.text)
            .into_iter()
            .filter(|&span| clear_of(&quotes, span));
        acts.extend(plain.filter_map(|(from, to)| Some(told.whose(subject(passage.text.get(from..to)?)?.name))));
        for (start, met) in names_in(&passage.text) {
            let name = told.whose(met.name);
            let known = found.iter().position(|one| one.name == name);
            let acting = acts.contains(&name) && told.a_person(&name);
            let told_here = clear_of(&quotes, (start, start + 1));
            match known.and_then(|at| found.get_mut(at)) {
                Some(one) => one.times += usize::from(told_here),
                None if acting && told_here => found.push(Present { name, times: 1 }),
                None => {}
            }
        }
    }
    found
}

fn lines<'a>(
    told: &Told,
    read: &'a [Passage],
    people: &[Present],
    here: &impl Fn(&Passage) -> bool,
) -> HashMap<Name, Line<'a>> {
    let mut best: HashMap<Name, Line<'a>> = HashMap::new();
    for (at, passage) in read.iter().enumerate() {
        let quotes = quoted(&passage.text);
        let order = (here(passage), at);
        let plain = sentences(&passage.text)
            .into_iter()
            .filter(|&span| clear_of(&quotes, span));
        let narrated = plain.filter_map(|span| Line::told(passage, span, order));
        for (name, line) in narrated.chain(Line::said(passage, order)) {
            let name = told.whose(name);
            let wanted = people.iter().any(|one| one.name == name);
            if wanted && best.get(&name).is_none_or(|known| line.better(known)) {
                best.insert(name, line);
            }
        }
    }
    best
}

fn clear_of(quotes: &[(usize, usize)], (from, to): (usize, usize)) -> bool {
    !quotes.iter().any(|&(open, shut)| open < to && from < shut)
}

fn before(limit: &Scope, (href, offset): (&str, i32)) -> Vec<Passage> {
    let last = limit.passages.iter().rposition(|passage| passage.href == href);
    let read = limit.passages.get(..=last.unwrap_or(usize::MAX - 1));
    let read = read.unwrap_or(&limit.passages).iter();
    let read = read.filter(|passage| passage.href != href || passage.start < offset);
    let cut = |passage: &Passage| {
        let mut passage = passage.clone();
        if passage.href == href && passage.end > offset {
            let left = usize::try_from(offset - passage.start).unwrap_or_default();
            passage.text.truncate(left);
            passage.end = offset;
        }
        passage
    };
    read.map(cut).collect()
}

pub fn chapter_people(limit: &Scope, numbers: &Numbers<'_>, place: (&str, i32)) -> ChapterPeople {
    let now = (place.0, (place.1 - 1).max(0));
    let limit = numbers.scope(&in_paragraphs(limit), Some(place));
    people_in(&before(&limit, place), |passage| {
        numbers.same_chapter((&passage.href, passage.start), now)
    })
}

fn people_in(read: &[Passage], here: impl Fn(&Passage) -> bool) -> ChapterPeople {
    let told = Told::new(read);
    if !told.a_story() {
        return Known::Unsure.into();
    }
    let chapter: Vec<(usize, &Passage)> = read.iter().enumerate().filter(|(_, passage)| here(passage)).collect();
    let found = present(&told, &chapter);
    let mut lines = lines(&told, read, &found, &here);
    let mut order: Vec<usize> = (0..found.len()).collect();
    order.sort_by_key(|&at| std::cmp::Reverse(found.get(at).map_or(0, |one| one.times)));
    let mut picked: Vec<(usize, &Name)> = Vec::new();
    for at in order {
        let Some(one) = found.get(at).filter(|one| lines.contains_key(&one.name)) else {
            continue;
        };
        if picked.len() < MOST && !picked.iter().any(|(_, known)| told.may_be_one(known, &one.name)) {
            picked.push((at, &one.name));
        }
    }
    picked.sort_by_key(|(at, _)| *at);
    let seen = picked
        .into_iter()
        .filter_map(|(_, name)| lines.remove(name)?.seen(name));
    let people: Vec<Seen> = seen.collect();
    ChapterPeople {
        state: if people.is_empty() { Known::Nobody } else { Known::Known },
        people,
    }
}

impl Line<'_> {
    fn seen(self, name: &Name) -> Option<Seen> {
        let (from, to) = self.at;
        Some(Seen {
            name: name.shown.clone(),
            quote: string(self.passage.text.get(from..to)?),
            href: self.passage.href.clone(),
            start: self.passage.start + int(from),
            end: self.passage.start + int(to),
            here: self.here(),
        })
    }
}
