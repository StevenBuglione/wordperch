use crate::rules::scope::Passage;
use crate::rules::test_me::people::{Name, name_at, word_end};
use crate::rules::test_me::voice::{SPOKEN, spoken};
use crate::rules::text::{any_of, is, is_letter, is_lower, is_upper, trim_end, words};

const SHORTEST: usize = 30;
const CLEAR: usize = 45;
const LONGEST: usize = 110;
const LONGEST_NAMING: usize = 160;
const QUOTES: &[(u16, u16)] = &[(0x201C, 0x201D), (0x2018, 0x2019), (0x22, 0x22), (0xAB, 0xBB)];
const HUMAN: &[&str] = &[
    "thought",
    "smiled",
    "laughed",
    "looked",
    "felt",
    "knew",
    "wished",
    "hoped",
    "nodded",
    "spoke",
    "listened",
    "wondered",
    "believed",
    "wanted",
    "remembered",
    "forgot",
    "told",
    "blushed",
    "bowed",
    "walked",
    "sat",
    "stood",
    "went",
    "came",
    "ran",
    "turned",
    "wept",
    "frowned",
    "shrugged",
    "glanced",
    "stared",
    "decided",
    "resolved",
    "hesitated",
    "talked",
    "slept",
    "ate",
    "drank",
    "read",
    "wrote",
    "heard",
    "saw",
    "took",
    "shook",
    "loved",
    "hated",
    "feared",
    "waited",
    "climbed",
    "hid",
    "crept",
    "knelt",
    "watched",
    "confronted",
    "refused",
    "promised",
    "agreed",
    "begged",
    "insisted",
    "apologised",
    "apologized",
    "learned",
    "learnt",
    "thinks",
    "believes",
    "smiles",
    "laughs",
    "feels",
    "knows",
    "wishes",
    "hopes",
    "nods",
    "speaks",
    "listens",
    "wonders",
    "wants",
    "remembers",
    "forgets",
    "tells",
    "sits",
    "walks",
    "frowns",
    "shrugs",
    "glances",
    "stares",
    "decides",
    "hesitates",
    "talks",
    "sleeps",
    "eats",
    "drinks",
    "hears",
    "sees",
    "watches",
    "climbs",
    "hides",
    "creeps",
    "kneels",
    "refuses",
    "promises",
    "agrees",
    "begs",
    "insists",
    "loves",
    "hates",
    "fears",
    "waits",
    "left",
    "called",
    "picked",
    "pulled",
    "pushed",
    "opened",
    "lifted",
    "grabbed",
    "leaves",
    "calls",
    "picks",
    "pulls",
    "pushes",
    "opens",
    "lifts",
    "grabs",
];
const JOINS: &[&str] = &["and", "or", "nor", "but", "of", "to", "in", "at", "from", "for", "than"];
const LEADS: &[&str] = &[
    "When", "As", "After", "Before", "While", "On", "In", "At", "With", "Then", "Once", "Until", "Though", "Although",
];
const POINTING: &[&str] = &[
    "him", "them", "it", "this", "that", "these", "those", "such", "they", "former", "latter",
];

pub(super) struct Subject {
    pub(super) name: Name,
    pub(super) human: bool,
    pub(super) about: bool,
}

pub(super) fn quoted(text: &[u16]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(&unit) = text.get(at) {
        let fresh = at == 0 || text.get(at - 1).is_some_and(|&before| !is_letter(before.into()));
        let Some(&(_, shut)) = QUOTES.iter().find(|(open, _)| *open == unit && fresh) else {
            at += 1;
            continue;
        };
        let closes = |end: &usize| {
            let letter = |at: usize| text.get(at).is_some_and(|&unit| is_letter(unit.into()));
            text.get(*end) == Some(&shut) && !(shut == 0x2019 && letter(end + 1))
        };
        let end = (at + 1..text.len()).find(closes).map_or(text.len(), |end| end + 1);
        out.push((at, end));
        at = end;
    }
    out
}

fn next(text: &[u16], from: usize) -> Option<(&[u16], usize)> {
    let at = from + usize::from(text.get(from) == Some(&0x20));
    let end = word_end(text, at);
    (end > at).then_some((text.get(at..end)?, end))
}

fn any(word: &[u16], of: &[&str]) -> bool {
    of.iter().any(|one| is(word, one))
}

fn ends(word: &[u16], with: &str) -> bool {
    word.len() > with.len() + 1 && word.get(word.len() - with.len()..).is_some_and(|end| is(end, with))
}

fn subject_goes_on(word: &[u16]) -> bool {
    word.first().is_some_and(|&unit| is_lower(unit.into())) && !any(word, JOINS)
}

pub(super) fn subject(text: &[u16]) -> Option<Subject> {
    subject_at(text, 0).or_else(|| {
        let lead = text.get(..word_end(text, 0)).filter(|lead| any(lead, LEADS))?;
        let comma = lead.len() + text.get(lead.len()..)?.iter().position(|&unit| unit == 0x2C)?;
        subject_at(text, comma + 2)
    })
}

fn subject_at(text: &[u16], from: usize) -> Option<Subject> {
    let met = name_at(text, from).filter(|met| !met.name.owns())?;
    let article = |word: &[u16]| any(word, &["a", "an", "the", "one"]);
    if text.get(met.end) == Some(&0x2C) {
        let (word, _) = next(text, met.end + 1)?;
        return subject_goes_on(word).then_some(Subject {
            name: met.name,
            human: any(word, &["who"]),
            about: article(word),
        });
    }
    if text.get(met.end) != Some(&0x20) {
        return None;
    }
    let (mut word, mut end) = next(text, met.end)?;
    if ends(word, "ly") {
        (word, end) = next(text, end)?;
    }
    let human = any(word, HUMAN) || any(word, SPOKEN);
    let about = any(word, &["was", "is"]) && next(text, end).is_some_and(|(after, _)| article(after));
    subject_goes_on(word).then_some(Subject {
        name: met.name,
        human,
        about,
    })
}

fn whole(text: &[u16]) -> bool {
    text.first().is_some_and(|&unit| is_upper(unit.into()))
        && text.last().is_some_and(|&unit| any_of(".!?")(unit))
        && !text.iter().any(|&unit| any_of("“”\"«»‘")(unit))
}

#[derive(Debug, Clone, Copy)]
pub(in crate::rules) struct Line<'a> {
    pub(in crate::rules) passage: &'a Passage,
    pub(in crate::rules) at: (usize, usize),
    worth: (bool, bool, std::cmp::Reverse<usize>, bool, usize),
}

impl<'a> Line<'a> {
    pub(super) fn told(passage: &'a Passage, at: (usize, usize), order: (bool, usize)) -> Option<(Name, Self)> {
        let text = passage.text.get(at.0..at.1)?;
        let subject = subject(text).filter(|_| whole(text))?;
        Some((subject.name, Self::of(passage, at, order, subject.about)?))
    }

    pub(super) fn naming(passage: &'a Passage, at: (usize, usize), order: usize) -> Option<Self> {
        passage.text.get(at.0..at.1).filter(|text| whole(text))?;
        Self::within(LONGEST_NAMING, passage, at, (true, order), false)
    }

    pub(super) fn said(passage: &'a Passage, order: (bool, usize)) -> Vec<(Name, Self)> {
        let text = passage.text.as_slice();
        let starts = |from: usize| {
            let before = text.get(..from).map(trim_end).and_then(<[u16]>::last);
            before.is_none_or(|&unit| any_of(".!?”")(unit))
        };
        let whole = |from: usize, to: usize| starts(from) && text.get(to) == Some(&0x2E);
        let asks = |close: usize| text.get(close - 1).is_some_and(|&unit| any_of("?!")(unit));
        let lines = spoken(order.1, text).into_iter().filter_map(|one| {
            let (from, to) = one.shown;
            let close = one.said.1;
            let tagged = whole(from, to).then(|| Self::of(passage, (from, to + 1), order, false));
            let alone = || (starts(from) && asks(close)).then(|| Self::of(passage, (from, close + 1), order, false));
            Some((one.by, tagged.flatten().or_else(|| alone().flatten())?))
        });
        lines.collect()
    }

    fn of(passage: &'a Passage, at: (usize, usize), order: (bool, usize), about: bool) -> Option<Self> {
        Self::within(LONGEST, passage, at, order, about)
    }

    fn within(
        longest: usize,
        passage: &'a Passage,
        at: (usize, usize),
        order: (bool, usize),
        about: bool,
    ) -> Option<Self> {
        let text = passage.text.get(at.0..at.1)?;
        let vague = words(text)
            .into_iter()
            .filter(|word| {
                any(
                    word.split(|&unit| !is_letter(unit.into())).next().unwrap_or_default(),
                    POINTING,
                )
            })
            .count();
        let plain = !text.iter().any(|&unit| any_of("[]_*\n")(unit));
        let fits = (SHORTEST..=longest).contains(&text.len()) && (vague == 0 || text.len() >= CLEAR);
        (plain && fits).then_some(Self {
            passage,
            at,
            worth: (order.0, about, std::cmp::Reverse(vague), text.len() >= CLEAR, order.1),
        })
    }

    pub(super) const fn here(&self) -> bool {
        self.worth.0
    }

    pub(super) fn better(&self, than: &Self) -> bool {
        self.worth > than.worth
    }
}
