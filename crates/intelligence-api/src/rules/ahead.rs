use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use unicode_general_category::{GeneralCategory as G, get_general_category};
use wordperch_core::utf16;

use super::forms::Forms;
use chapters::chapters;
use scripts::{han, kana, signs, unspaced};

mod chapters;
mod scripts;

pub const RUN: usize = 6;
const LEAST_WORDS: usize = 400;
const NOUNS_IN: usize = 8;
const KANA_IN: usize = 20;

const ASIDE: [&str; 52] = [
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
    "arabic",
    "chinese",
    "czech",
    "danish",
    "dutch",
    "english",
    "finnish",
    "french",
    "gaelic",
    "german",
    "greek",
    "hebrew",
    "hindi",
    "hungarian",
    "irish",
    "italian",
    "japanese",
    "korean",
    "latin",
    "norwegian",
    "persian",
    "polish",
    "portuguese",
    "romanian",
    "russian",
    "sanskrit",
    "spanish",
    "swedish",
    "thai",
    "turkish",
    "ukrainian",
    "vietnamese",
    "welsh",
];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Writing {
    #[default]
    Unreadable,
    Nothing,
    Latin,
    Other,
    WithoutCapitals,
    Chinese,
    Japanese,
    WithoutSpaces,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ahead {
    pub names: HashSet<String>,
    pub capital_nouns: bool,
    pub runs: Arc<HashSet<u64>>,
    pub writing: Writing,
    forms: Arc<Forms>,
}

#[derive(Debug, Clone, Default)]
pub struct Met {
    words: HashSet<String>,
    aside: HashSet<String>,
    runs: HashSet<u64>,
    forms: Arc<Forms>,
    up_to: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Past {
    Chapter(i32),
    Words,
    Name(String),
    Script(Option<String>),
    Unsure(Option<String>),
    Form(String),
    Stranger(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Word<'a> {
    pub at: usize,
    pub byte: usize,
    pub said: &'a str,
    pub opens: bool,
}

#[derive(Debug, Default)]
struct Seen {
    small: usize,
    within: usize,
    capital: usize,
}

#[derive(Debug, Default)]
struct Nouns {
    counted: usize,
    capitals: usize,
}

impl Nouns {
    fn add(&mut self, part: &str, opens: bool) {
        if !opens && !shouted(part) {
            self.counted += 1;
            self.capitals += usize::from(capital(part));
        }
    }
}

impl Seen {
    fn add(&mut self, part: &str, opens: bool) {
        if capital(part) {
            self.capital += 1;
            self.within += usize::from(!opens && !shouted(part));
        } else {
            self.small += 1;
        }
    }

    const fn name(&self) -> bool {
        self.capital > 0 && self.small == 0 || self.within > self.small
    }
}

impl Writing {
    const fn unspaced(self) -> bool {
        matches!(self, Self::Chinese | Self::Japanese | Self::WithoutSpaces)
    }

    const fn run(self) -> usize {
        match self {
            Self::Chinese => 8,
            Self::Japanese => 10,
            Self::WithoutSpaces => 16,
            Self::Unreadable | Self::Nothing | Self::Latin | Self::Other | Self::WithoutCapitals => RUN,
        }
    }
}

impl Past {
    pub fn word(&self) -> Option<&str> {
        match self {
            Self::Name(word) | Self::Form(word) | Self::Stranger(word) => Some(word),
            Self::Script(word) | Self::Unsure(word) => word.as_deref(),
            Self::Chapter(_) | Self::Words => None,
        }
    }
}

const fn joins(c: char) -> bool {
    matches!(c, ' ' | '\u{a0}' | ',' | ';' | '-')
}

const fn quote(c: char) -> bool {
    matches!(c, '\'' | '\u{2019}')
}

fn mark(c: char) -> bool {
    matches!(get_general_category(c), G::NonspacingMark | G::SpacingMark)
}

pub fn inside(c: char) -> bool {
    utf16::is_letter_or_digit(c) || mark(c)
}

pub fn words(text: &str) -> Vec<Word<'_>> {
    let mut out = Vec::new();
    let (mut at, mut opens) = (0, true);
    let mut begun: Option<(usize, usize, bool)> = None;
    for (byte, c) in text.char_indices().chain([(text.len(), ' ')]) {
        let (whole, alone) = (inside(c), unspaced(c) && !mark(c));
        if let Some((from, units, one)) = begun {
            let goes_on = if one { mark(c) } else { !alone && (whole || quote(c)) };
            if !goes_on {
                let said = text.get(from..byte).unwrap_or_default().trim_end_matches(quote);
                out.push(Word {
                    at: units,
                    byte: from,
                    said,
                    opens,
                });
                (begun, opens) = (None, false);
            }
        }
        if begun.is_none() && whole {
            begun = Some((byte, at, alone));
        } else if begun.is_none() {
            opens |= !joins(c);
        }
        at += c.len_utf16();
    }
    out
}

pub fn owner(word: &str) -> &str {
    let word = word
        .strip_suffix(['s', 'S'])
        .filter(|rest| rest.ends_with(quote))
        .unwrap_or(word);
    word.trim_end_matches(quote)
}

fn capital(part: &str) -> bool {
    part.chars().nth(1).is_some() && part.starts_with(char::is_uppercase)
}

fn shouted(part: &str) -> bool {
    capital(part) && !part.contains(char::is_lowercase)
}

fn parts_in<'a>(found: &[Word<'a>]) -> impl Iterator<Item = (&'a str, bool)> {
    found.iter().flat_map(|word| {
        let opens = word.opens;
        let split = word.said.split(quote).filter(|part| !part.is_empty());
        split.map(move |part| (part, opens))
    })
}

fn parts(text: &str) -> Vec<(&str, bool)> {
    parts_in(&words(text)).collect()
}

fn plain_in(found: &[Word<'_>]) -> Vec<String> {
    let one = |word: &Word<'_>| owner(word.said).to_lowercase().replace('\u{2019}', "'");
    found.iter().map(one).collect()
}

pub fn plain(text: &str) -> Vec<String> {
    plain_in(&words(text))
}

fn run(words: &[String]) -> u64 {
    let mut hasher = DefaultHasher::new();
    words.hash(&mut hasher);
    hasher.finish()
}

fn runs(found: &[Word<'_>], length: usize) -> Vec<u64> {
    plain_in(found).windows(length).map(run).collect()
}

fn writing(texts: &[&str]) -> Option<Writing> {
    let (mut all, mut cased, mut latin) = (0_usize, 0_usize, 0_usize);
    let (mut close, mut japanese) = (0_usize, 0_usize);
    for c in texts.iter().flat_map(|text| text.chars()).filter(|c| c.is_alphabetic()) {
        all += 1;
        cased += usize::from(c.is_lowercase() || c.is_uppercase());
        latin += usize::from(c < '\u{250}');
        close += usize::from(unspaced(c));
        japanese += usize::from(kana(c));
    }
    match all {
        0 => None,
        _ if close * 2 > all && japanese * KANA_IN > all => Some(Writing::Japanese),
        _ if close * 2 > all && texts.iter().any(|text| text.contains(han)) => Some(Writing::Chinese),
        _ if close * 2 > all => Some(Writing::WithoutSpaces),
        _ if cased * 2 < all => Some(Writing::WithoutCapitals),
        _ if latin * 2 > all => Some(Writing::Latin),
        _ => Some(Writing::Other),
    }
}

impl Ahead {
    pub fn new(read: &[&str], ahead: &[&str]) -> Self {
        let writing = writing(ahead).unwrap_or(if read.is_empty() {
            Writing::Unreadable
        } else {
            Writing::Nothing
        });
        let length = writing.run();
        let (mut seen, mut nouns) = (HashMap::<String, Seen>::new(), Nouns::default());
        let (mut unread, mut forms) = (HashSet::new(), Forms::default());
        for text in ahead {
            let found = words(text);
            for (part, opens) in parts_in(&found) {
                seen.entry(part.to_lowercase()).or_default().add(part, opens);
                nouns.add(part, opens);
            }
            unread.extend(runs(&found, length));
            forms.add(text, &found);
        }
        for text in read {
            let found = words(text);
            parts_in(&found).for_each(|(part, opens)| nouns.add(part, opens));
            for known in runs(&found, length) {
                unread.remove(&known);
            }
        }
        let new = seen.into_iter().filter(|(_, one)| one.name());
        let mut names: HashSet<String> = new.map(|(word, _)| word).collect();
        if writing.unspaced() {
            names.extend(scripts::names(read, ahead));
        }
        Self {
            names,
            capital_nouns: nouns.counted >= LEAST_WORDS && nouns.capitals * NOUNS_IN >= nouns.counted,
            runs: Arc::new(unread),
            writing,
            forms: Arc::new(forms),
        }
    }

    pub fn judge(&self, met: &Met, before: &[String], text: &str) -> Result<(), Past> {
        let (told, rest) = chapters(text);
        if self.writing != Writing::Nothing {
            if let Some(later) = told.into_iter().find(|at| *at > met.up_to) {
                return Err(Past::Chapter(later));
            }
            let said: Vec<String> = before.iter().cloned().chain(plain(text)).collect();
            let unread = |run: &u64| self.runs.contains(run) && !met.runs.contains(run);
            if said.windows(self.writing.run()).map(run).any(|run| unread(&run)) {
                return Err(Past::Words);
            }
        }
        let new: Vec<(&str, bool)> = parts(&rest)
            .into_iter()
            .filter(|(part, _)| !met.words.contains(&part.to_lowercase()))
            .collect();
        let capitals = || new.iter().filter(|(part, _)| capital(part));
        if let Some((name, _)) = capitals().find(|(part, _)| self.names.contains(&part.to_lowercase())) {
            return Err(Past::Name((*name).to_owned()));
        }
        let unmet = |sign: &&str| self.names.contains(*sign) && !met.words.contains(*sign);
        if self.writing.unspaced()
            && let Some(name) = signs(text).find(unmet)
        {
            return Err(Past::Name(name.to_owned()));
        }
        if self.writing != Writing::Nothing
            && let Some(form) = met.forms.unmet(text, self.capital_nouns)
        {
            let past = if self.forms.has(&form) { Past::Name } else { Past::Form };
            return Err(past(form.join(" ")));
        }
        let stranger = capitals()
            .find(|(part, opens)| !opens && !self.capital_nouns && !met.aside(part))
            .map(|(word, _)| (*word).to_owned());
        let unsure = || {
            let word = new.iter().find(|(part, _)| part.contains(|c: char| !c.is_numeric()));
            Err(Past::Unsure(word.map(|(part, _)| (*part).to_owned())))
        };
        match (self.writing, writing(&[text])) {
            (book, Some(told)) if book.unspaced() && told.unspaced() => Err(Past::Unsure(None)),
            (book, None) if book.unspaced() => Err(Past::Unsure(None)),
            (Writing::Unreadable, _) | (Writing::WithoutCapitals, None | Some(Writing::WithoutCapitals)) => unsure(),
            (book, Some(told)) if book != told && book != Writing::Nothing => Err(Past::Script(stranger)),
            (_, _) => stranger.map_or(Ok(()), |word| Err(Past::Stranger(word))),
        }
    }
}

impl Met {
    pub fn new(read: &[&str], said: &[&str], up_to: Option<i32>) -> Self {
        let (mut met, mut forms) = (HashSet::new(), Forms::default());
        for text in read.iter().chain(said) {
            let found = words(text);
            met.extend(parts_in(&found).map(|(part, _)| part.to_lowercase()));
            forms.add(text, &found);
        }
        let signs = said.iter().flat_map(|text| signs(text)).map(str::to_owned);
        let lengths = [
            Writing::Latin,
            Writing::Chinese,
            Writing::Japanese,
            Writing::WithoutSpaces,
        ]
        .map(Writing::run);
        let runs = |length: usize| said.iter().flat_map(move |text| runs(&words(text), length));
        met.extend(signs);
        Self {
            words: met,
            aside: HashSet::new(),
            runs: lengths.into_iter().flat_map(runs).collect(),
            forms: Arc::new(forms),
            up_to: up_to.unwrap_or(0),
        }
    }

    #[must_use]
    pub fn setting_aside(mut self, words: &[&str]) -> Self {
        let found = words.iter().flat_map(|text| parts(text));
        self.aside.extend(found.map(|(part, _)| part.to_lowercase()));
        self
    }

    fn aside(&self, word: &str) -> bool {
        let word = word.to_lowercase();
        ASIDE.contains(&word.as_str()) || self.aside.contains(&word)
    }

    pub fn named(&self, text: &str) -> bool {
        let named = |(part, opens): &(&str, bool)| !opens && capital(part) && !self.aside(part);
        parts(text).iter().any(named)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const READ: &str = "Mara lit the lamp in the old tower.";
    const LATER: &str = "At dawn Captain Osric burned the bridge behind them all.";

    fn judged(ahead: &Ahead, text: &str) -> Option<Past> {
        ahead.judge(&Met::new(&[READ], &[], Some(2)), &[], text).err()
    }

    #[test]
    fn a_refusal_says_why_and_the_surest_reason_comes_first() {
        let ahead = Ahead::new(&[READ], &[LATER]);
        for (text, past) in [
            ("Mara lit it in chapter two.", None),
            ("Osric is in chapter 3, like Saruman.", Some(Past::Chapter(3))),
            ("Osric burned the bridge behind them all.", Some(Past::Words)),
            ("Is Saruman like Osric?", Some(Past::Name("Osric".into()))),
            ("А это Озрик", Some(Past::Script(Some("Озрик".into())))),
            ("А это он", Some(Past::Script(None))),
        ] {
            assert_eq!(judged(&ahead, text), past, "{text}");
        }
    }

    #[test]
    fn a_book_it_cannot_judge_says_so_and_names_the_word() {
        let mara = "مارا هنا";
        let uncased = Ahead::new(&[mara], &["أوسريك هناك"]);
        let met = Met::new(&[mara], &[], Some(2));
        let judged = |ahead: &Ahead, text: &str| ahead.judge(&met, &[], text).err();
        assert_eq!(judged(&uncased, "مارا"), Some(Past::Unsure(None)));
        let word = Some("أوسريك".to_owned());
        assert_eq!(judged(&uncased, "أوسريك هنا"), Some(Past::Unsure(word)));
        for unreadable in [Ahead::default(), Ahead::new(&[], &[]), Ahead::new(&[], &["", "12"])] {
            assert_eq!(judged(&unreadable, "مارا"), Some(Past::Unsure(None)));
        }
    }

    #[test]
    fn once_the_book_is_finished_only_names_from_elsewhere_are_left() {
        let done = Ahead::new(&[READ], &[""]);
        assert_eq!(judged(&done, "It ends in chapter 40."), None);
        let stranger = Some(Past::Stranger("Saruman".into()));
        assert_eq!(judged(&done, "It sounds like Saruman."), stranger);
    }

    #[test]
    fn a_word_keeps_its_accents_and_its_place() {
        let found = words("“L’Ombre” — हिंदी cafe\u{301}");
        let found: Vec<_> = found.iter().map(|word| (word.at, word.said, word.opens)).collect();
        assert_eq!(
            found,
            [(1, "L’Ombre", true), (12, "हिंदी", true), (18, "cafe\u{301}", false)]
        );
    }
}
