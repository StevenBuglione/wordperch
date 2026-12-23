use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, LazyLock};

use regex::{Captures, Regex};
use unicode_general_category::{GeneralCategory as G, get_general_category};
use wordperch_core::utf16;

pub const RUN: usize = 6;
const LEAST_WORDS: usize = 400;
const NOUNS_IN: usize = 8;

static CHAPTER: LazyLock<Option<Regex>> = LazyLock::new(|| {
    let labels = r"chapters?|ch\.|cap[ií]tulos?|chapitres?|kapitel[ns]?|capitol[oi]|глав[аеуы]|الفصل";
    let more = r"\s*(?:-|–|to|and|a|y|bis|und)\s*([0-9]{1,4})";
    Regex::new(&format!(r"(?i)\b(?:{labels})\s+([0-9]{{1,4}}|\p{{L}}+)(?:{more})?")).ok()
});

const NUMBERS: [(i32, &[&str]); 27] = [
    (1, &["one", "uno", "eins"]),
    (2, &["two", "dos", "zwei"]),
    (3, &["three", "tres", "drei"]),
    (4, &["four", "cuatro", "vier"]),
    (5, &["five", "cinco", "fünf"]),
    (6, &["six", "seis", "sechs"]),
    (7, &["seven", "siete", "sieben"]),
    (8, &["eight", "ocho", "acht"]),
    (9, &["nine", "nueve", "neun"]),
    (10, &["ten", "diez", "zehn"]),
    (11, &["eleven", "once", "elf"]),
    (12, &["twelve", "doce", "zwölf"]),
    (13, &["thirteen", "trece", "dreizehn"]),
    (14, &["fourteen", "catorce", "vierzehn"]),
    (15, &["fifteen", "quince", "fünfzehn"]),
    (16, &["sixteen", "dieciséis", "sechzehn"]),
    (17, &["seventeen", "diecisiete", "siebzehn"]),
    (18, &["eighteen", "dieciocho", "achtzehn"]),
    (19, &["nineteen", "diecinueve", "neunzehn"]),
    (20, &["twenty", "veinte", "zwanzig"]),
    (30, &["thirty", "treinta", "dreißig"]),
    (40, &["forty", "cuarenta", "vierzig"]),
    (50, &["fifty", "cincuenta", "fünfzig"]),
    (60, &["sixty", "sesenta", "sechzig"]),
    (70, &["seventy", "setenta", "siebzig"]),
    (80, &["eighty", "ochenta", "achtzig"]),
    (90, &["ninety", "noventa", "neunzig"]),
];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Writing {
    #[default]
    Unreadable,
    Nothing,
    Latin,
    Other,
    WithoutCapitals,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ahead {
    pub names: HashSet<String>,
    pub capital_nouns: bool,
    pub runs: Arc<HashSet<u64>>,
    pub writing: Writing,
}

#[derive(Debug, Clone, Default)]
pub struct Met {
    words: HashSet<String>,
    runs: HashSet<u64>,
    up_to: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Past {
    Chapter(i32),
    Words,
    Name(String),
    Script(Option<String>),
    Unsure(Option<String>),
    Stranger(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Word<'a> {
    pub at: usize,
    pub said: &'a str,
    pub opens: bool,
}

#[derive(Debug, Default)]
struct Seen {
    small: usize,
    within: usize,
    capital: usize,
}

impl Past {
    pub fn word(&self) -> Option<&str> {
        match self {
            Self::Name(word) | Self::Stranger(word) => Some(word),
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

pub fn inside(c: char) -> bool {
    utf16::is_letter_or_digit(c) || matches!(get_general_category(c), G::NonspacingMark | G::SpacingMark)
}

pub fn words(text: &str) -> Vec<Word<'_>> {
    let mut out = Vec::new();
    let (mut at, mut opens) = (0, true);
    let mut begun: Option<(usize, usize)> = None;
    for (byte, c) in text.char_indices().chain([(text.len(), ' ')]) {
        match begun {
            None if inside(c) => begun = Some((byte, at)),
            None => opens |= !joins(c),
            Some(_) if inside(c) || quote(c) => {}
            Some((from, at)) => {
                let said = text.get(from..byte).unwrap_or_default().trim_end_matches(quote);
                out.push(Word { at, said, opens });
                begun = None;
                opens = !joins(c);
            }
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

fn parts(text: &str) -> Vec<(&str, bool)> {
    let mut out = Vec::new();
    for word in words(text) {
        let split = word.said.split(quote).filter(|part| !part.is_empty());
        out.extend(split.map(|part| (part, word.opens)));
    }
    out
}

pub fn plain(text: &str) -> Vec<String> {
    let one = |word: Word<'_>| owner(word.said).to_lowercase().replace('\u{2019}', "'");
    words(text).into_iter().map(one).collect()
}

fn run(words: &[String]) -> u64 {
    let mut hasher = DefaultHasher::new();
    words.hash(&mut hasher);
    hasher.finish()
}

fn runs(text: &str) -> Vec<u64> {
    plain(text).windows(RUN).map(run).collect()
}

fn writing(texts: &[&str]) -> Option<Writing> {
    let (mut all, mut cased, mut latin) = (0_usize, 0_usize, 0_usize);
    for c in texts.iter().flat_map(|text| text.chars()).filter(|c| c.is_alphabetic()) {
        all += 1;
        cased += usize::from(c.is_lowercase() || c.is_uppercase());
        latin += usize::from(c < '\u{250}');
    }
    match all {
        0 => None,
        _ if cased * 2 < all => Some(Writing::WithoutCapitals),
        _ if latin * 2 > all => Some(Writing::Latin),
        _ => Some(Writing::Other),
    }
}

fn number(told: &str) -> Option<i32> {
    let told = told.to_lowercase();
    let named = || NUMBERS.iter().find(|(_, names)| names.contains(&told.as_str()));
    told.parse().ok().or_else(|| named().map(|(number, _)| *number))
}

fn chapters(text: &str) -> (Vec<i32>, String) {
    let mut found = Vec::new();
    let Some(chapter) = CHAPTER.as_ref() else {
        return (found, text.to_owned());
    };
    let rest = chapter.replace_all(text, |told: &Captures<'_>| {
        let numbers = [1, 2].map(|group| told.get(group).and_then(|one| number(one.as_str())));
        let before = found.len();
        found.extend(numbers.into_iter().flatten());
        let whole = told.get(0).map_or("", |whole| whole.as_str());
        if found.len() > before { "0" } else { whole }.to_owned()
    });
    let rest = rest.into_owned();
    (found, rest)
}

impl Ahead {
    pub fn new(read: &[&str], ahead: &[&str]) -> Self {
        let mut seen: HashMap<String, Seen> = HashMap::new();
        for (part, opens) in ahead.iter().flat_map(|text| parts(text)) {
            let one = seen.entry(part.to_lowercase()).or_default();
            if capital(part) {
                one.capital += 1;
                one.within += usize::from(!opens && !shouted(part));
            } else {
                one.small += 1;
            }
        }
        let new = |one: &Seen| one.capital > 0 && one.small == 0 || one.within > one.small;
        let names = seen.into_iter().filter(|(_, one)| new(one)).map(|(word, _)| word);
        let mut unread: HashSet<u64> = ahead.iter().flat_map(|text| runs(text)).collect();
        for known in read.iter().flat_map(|text| runs(text)) {
            unread.remove(&known);
        }
        let (mut counted, mut capitals) = (0_usize, 0_usize);
        for (part, opens) in read.iter().chain(ahead).flat_map(|text| parts(text)) {
            if !opens && !shouted(part) {
                counted += 1;
                capitals += usize::from(capital(part));
            }
        }
        Self {
            names: names.collect(),
            capital_nouns: counted >= LEAST_WORDS && capitals * NOUNS_IN >= counted,
            runs: Arc::new(unread),
            writing: writing(ahead).unwrap_or(if read.is_empty() {
                Writing::Unreadable
            } else {
                Writing::Nothing
            }),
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
            if said.windows(RUN).map(run).any(|run| unread(&run)) {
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
        let stranger = capitals()
            .find(|(_, opens)| !opens && !self.capital_nouns)
            .map(|(word, _)| (*word).to_owned());
        let unsure = || {
            let word = new
                .iter()
                .find(|(part, _)| part.contains(|c: char| !c.is_ascii_digit()));
            Err(Past::Unsure(word.map(|(part, _)| (*part).to_owned())))
        };
        match (self.writing, writing(&[text])) {
            (Writing::Unreadable, _) | (Writing::WithoutCapitals, None | Some(Writing::WithoutCapitals)) => unsure(),
            (book, Some(told)) if book != told && book != Writing::Nothing => Err(Past::Script(stranger)),
            (_, _) => stranger.map_or(Ok(()), |word| Err(Past::Stranger(word))),
        }
    }
}

impl Met {
    pub fn new(read: &[&str], said: &[&str], up_to: Option<i32>) -> Self {
        let words = read.iter().chain(said).flat_map(|text| parts(text));
        Self {
            words: words.map(|(part, _)| part.to_lowercase()).collect(),
            runs: said.iter().flat_map(|text| runs(text)).collect(),
            up_to: up_to.unwrap_or(0),
        }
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
