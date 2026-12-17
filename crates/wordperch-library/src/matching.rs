//! Whether two catalog entries are likely the same book (Kotlin `library/matching/BookMatching.kt`): a shared ISBN,
//! the same file, or the same title and author once spelling details are set aside. It only ever suggests; the
//! owner decides.
//!
//! The text rules follow Java 17's: Unicode normalisation (NFKC, then NFD), `\p{M}`, `\p{L}` and `\p{N}` by
//! general category, `\b` around a letter, digit or `_`, `\s` as ASCII whitespace, and `lowercase()` as
//! `Locale.ROOT`.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use unicode_general_category::{GeneralCategory as G, get_general_category};
use unicode_normalization::UnicodeNormalization as _;
use wordperch_domain::kotlin;

/// How sure a suggestion is, strongest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Confidence {
    /// Both works were read from the same file.
    File,
    Isbn,
    TitleAndAuthor,
    Title,
}

impl Confidence {
    /// The reason the owner's view gives.
    pub const fn reason(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Isbn => "isbn",
            Self::TitleAndAuthor => "title_and_author",
            Self::Title => "title",
        }
    }
}

/// One catalog entry, as matching sees it.
#[derive(Debug, Clone)]
pub struct Entry {
    pub work: String,
    pub title: String,
    pub isbn: Option<String>,
    pub writers: Vec<String>,
}

/// A likely pair: `a` sorts before `b`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pair {
    pub a: String,
    pub b: String,
    pub confidence: Confidence,
}

/// Kotlin's `String.compareTo`: by UTF-16 code unit.
pub fn utf16_cmp(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// `raw` as an ISBN-13 with a valid check digit: an ISBN-10 is converted, and hyphens and spaces are dropped. Anything
/// else, including a number whose check digit is wrong, is `None`.
pub fn isbn13(raw: Option<&str>) -> Option<String> {
    // `isDigit()` is a decimal digit of any script; `uppercase()` only changes the `x`.
    let s: Vec<char> = raw?
        .chars()
        .filter(|&c| is_digit(c) || c == 'X' || c == 'x')
        .map(|c| if c == 'x' { 'X' } else { c })
        .collect();
    match s.len() {
        10 => {
            if !s[..9].iter().all(|&c| is_digit(c)) {
                return None;
            }
            let mut sum = 0;
            for (weight, &c) in (1..=10).rev().zip(&s) {
                sum += weight * if c == 'X' { 10 } else { digit_value(c)? };
            }
            if sum % 11 != 0 {
                return None;
            }
            // The digits stay as written; only the check digit is ASCII.
            let body: Vec<char> = "978".chars().chain(s[..9].iter().copied()).collect();
            let check = check13(&body)?;
            Some(body.iter().collect::<String>() + &check.to_string())
        }
        13 => {
            let prefixed = s[..3] == ['9', '7', '8'] || s[..3] == ['9', '7', '9'];
            let valid = s.iter().all(|&c| is_digit(c)) && prefixed && digit_value(s[12]) == check13(&s[..12]);
            valid.then(|| s.iter().collect())
        }
        _ => None,
    }
}

/// Kotlin's `Char.isDigit()`: a decimal digit in the Basic Multilingual Plane.
fn is_digit(c: char) -> bool {
    c.len_utf16() == 1 && get_general_category(c) == G::DecimalNumber
}

/// A decimal digit's value in any script, as `digitToInt()` reads it.
fn digit_value(c: char) -> Option<u32> {
    if !is_digit(c) {
        return None;
    }
    // Each script's digits are a run of ten from its zero, and no two runs touch.
    let mut zero = u32::from(c);
    while u32::from(c) - zero < 9
        && char::from_u32(zero - 1).is_some_and(|p| get_general_category(p) == G::DecimalNumber)
    {
        zero -= 1;
    }
    Some(u32::from(c) - zero)
}

fn check13(body: &[char]) -> Option<u32> {
    let mut sum = 0;
    for (i, &c) in body.iter().enumerate() {
        sum += digit_value(c)? * if i % 2 == 0 { 1 } else { 3 };
    }
    Some((10 - sum % 10) % 10)
}

fn letter(c: char) -> bool {
    matches!(
        get_general_category(c),
        G::UppercaseLetter | G::LowercaseLetter | G::TitlecaseLetter | G::ModifierLetter | G::OtherLetter
    )
}

fn number(c: char) -> bool {
    matches!(
        get_general_category(c),
        G::DecimalNumber | G::LetterNumber | G::OtherNumber
    )
}

fn mark(c: char) -> bool {
    matches!(
        get_general_category(c),
        G::NonspacingMark | G::SpacingMark | G::EnclosingMark
    )
}

/// Java 17's word character for `\b`: a letter, a decimal digit or `_`.
fn word(c: char) -> bool {
    c == '_' || letter(c) || get_general_category(c) == G::DecimalNumber
}

static FORMAT: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"[\[(](?:epub|pdf|cbz|cbr|cb7|mobi|azw3?|kepub|txt|audiobook|ebook|e-book)[\])]")
        .unwrap_or_else(|_| unreachable!("a fixed pattern"))
});

/// `replace(Regex("\\band\\b"), " ")`.
fn without_and(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let before = i == 0 || !word(chars[i - 1]);
        let after = chars.get(i + 3).is_none_or(|&c| !word(c));
        if before && after && chars[i..].starts_with(&['a', 'n', 'd']) {
            out.push(' ');
            i += 3;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// A title with its spelling details set aside: compatibility forms and accents, case, a leading article,
/// punctuation, and a trailing format label such as "(EPUB)". Series numbers stay, so "Book 2" never matches "Book 3".
pub fn title_key(title: &str) -> String {
    let plain: String = title.nfkc().collect::<String>().nfd().filter(|&c| !mark(c)).collect();
    let plain = plain.to_lowercase();
    let plain = FORMAT.replace_all(&plain, " ").replace('&', " ");
    let plain: String = without_and(&plain)
        .chars()
        .filter(|c| !matches!(c, '\'' | '\u{2019}' | '`'))
        .collect();
    let mut spaced = String::with_capacity(plain.len());
    let mut gap = false;
    for c in plain.chars() {
        if letter(c) || number(c) {
            spaced.push(c);
            gap = false;
        } else if !gap {
            spaced.push(' ');
            gap = true;
        }
    }
    let plain = kotlin::trim(&spaced);
    let plain = ["the ", "a ", "an "]
        .iter()
        .find_map(|article| plain.strip_prefix(article))
        .unwrap_or(plain);
    collapse_spaces(plain)
}

/// Java's `\s`: ASCII whitespace.
const fn java_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r')
}

fn collapse_spaces(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    for c in text.chars() {
        if java_space(c) {
            if !space {
                out.push(' ');
            }
            space = true;
        } else {
            out.push(c);
            space = false;
        }
    }
    out
}

/// Each writer's family name, written the same way: "Ursula K. Le Guin" and "Le Guin, Ursula" both give "guin".
pub fn family_names(writers: &[String]) -> HashSet<String> {
    writers
        .iter()
        .filter_map(|name| {
            let family = match name.split_once(',') {
                Some((before, _)) => before,
                None => kotlin::trim(name).rsplit(java_space).next().unwrap_or_default(),
            };
            let key = title_key(family);
            let last = key.rsplit(' ').next().unwrap_or_default();
            (!last.is_empty()).then(|| last.to_owned())
        })
        .collect()
}

/// Every likely pair among `entries`, strongest first. Entries of the same work are one book already. A pair in
/// `settled` (merged, or marked not duplicates) is never suggested again; works in `same_file` were read from one
/// file.
pub fn pairs<S: std::hash::BuildHasher>(
    entries: &[Entry],
    settled: &HashSet<(String, String), S>,
    same_file: &[(String, String)],
) -> Vec<Pair> {
    let mut found: HashMap<(String, String), Confidence> = HashMap::new();
    let mut offer = |x: &Entry, y: &Entry, c: Confidence| {
        if x.work == y.work {
            return;
        }
        let key = if utf16_cmp(&x.work, &y.work) == Ordering::Less {
            (x.work.clone(), y.work.clone())
        } else {
            (y.work.clone(), x.work.clone())
        };
        if settled.contains(&key) {
            return;
        }
        let had = found.entry(key).or_insert(c);
        if c < *had {
            *had = c;
        }
    };
    let by_work: HashMap<&str, &Entry> = entries.iter().map(|e| (e.work.as_str(), e)).collect();
    for (a, b) in same_file {
        if let (Some(x), Some(y)) = (by_work.get(a.as_str()), by_work.get(b.as_str())) {
            offer(x, y, Confidence::File);
        }
    }
    for same in groups(
        entries
            .iter()
            .filter_map(|e| isbn13(e.isbn.as_deref()).map(|isbn| (isbn, e))),
    ) {
        for i in 0..same.len() {
            for j in i + 1..same.len() {
                offer(same[i], same[j], Confidence::Isbn);
            }
        }
    }
    let titled = entries
        .iter()
        .map(|e| (title_key(&e.title), e))
        .filter(|(k, _)| !k.is_empty());
    for same in groups(titled) {
        for i in 0..same.len() {
            for j in i + 1..same.len() {
                let x = family_names(&same[i].writers);
                let y = family_names(&same[j].writers);
                if !x.is_empty() && !y.is_empty() && !x.is_disjoint(&y) {
                    offer(same[i], same[j], Confidence::TitleAndAuthor);
                } else if x.is_empty() || y.is_empty() {
                    // Different writers under one title are different books; a missing writer can't tell.
                    offer(same[i], same[j], Confidence::Title);
                }
            }
        }
    }
    let mut out: Vec<Pair> = found
        .into_iter()
        .map(|((a, b), confidence)| Pair { a, b, confidence })
        .collect();
    out.sort_by(|x, y| {
        x.confidence
            .cmp(&y.confidence)
            .then_with(|| utf16_cmp(&x.a, &y.a))
            .then_with(|| utf16_cmp(&x.b, &y.b))
    });
    out
}

/// Kotlin's `groupBy(key).values`: the entries of each key in order, keys in order of first appearance.
fn groups<'a>(keyed: impl Iterator<Item = (String, &'a Entry)>) -> Vec<Vec<&'a Entry>> {
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<Vec<&Entry>> = Vec::new();
    for (key, entry) in keyed {
        let at = *index.entry(key).or_insert_with(|| {
            out.push(Vec::new());
            out.len() - 1
        });
        out[at].push(entry);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(work: &str, title: &str, isbn: Option<&str>, writers: &[&str]) -> Entry {
        Entry {
            work: work.into(),
            title: title.into(),
            isbn: isbn.map(Into::into),
            writers: writers.iter().map(|w| (*w).to_owned()).collect(),
        }
    }

    #[test]
    fn isbns_as_kotlin_reads_them() {
        assert_eq!(isbn13(Some("0-306-40615-2")).as_deref(), Some("9780306406157"));
        assert_eq!(isbn13(Some("978-0-306-40615-7")).as_deref(), Some("9780306406157"));
        assert_eq!(isbn13(Some("978-0-306-40615-8")), None);
        assert_eq!(isbn13(Some("080442957x")).as_deref(), Some("9780804429573"));
        assert_eq!(isbn13(Some("1234")), None);
        assert_eq!(isbn13(None), None);
    }

    #[test]
    fn titles_set_spelling_aside() {
        assert_eq!(title_key("The Lantern & the Moth (EPUB)"), "lantern the moth");
        assert_eq!(title_key("Café  Society"), "cafe society");
        assert_eq!(title_key("Bread and Butter"), "bread butter");
        assert_eq!(title_key("Sandy's Book 2"), "sandys book 2");
        assert_eq!(title_key("An Ｅｇｇ"), "egg");
        assert_eq!(title_key("!!!"), "");
    }

    #[test]
    fn family_names_agree_however_written() {
        let names = family_names(&["Ursula K. Le Guin".into(), "Le Guin, Ursula".into(), " ".into()]);
        assert_eq!(names, HashSet::from(["guin".to_owned()]));
    }

    #[test]
    fn pairs_strongest_first_and_settled_left_out() {
        let entries = [
            entry("b", "Lantern", Some("9780306406157"), &["Ann Reed"]),
            entry("a", "The Lantern", None, &["Reed, Ann"]),
            entry("c", "Lantern", Some("0306406152"), &[]),
            entry("d", "Lantern", None, &["Other Person"]),
        ];
        let found = pairs(&entries, &HashSet::new(), &[]);
        let shown: Vec<(&str, &str, &str)> = found
            .iter()
            .map(|p| (p.a.as_str(), p.b.as_str(), p.confidence.reason()))
            .collect();
        assert_eq!(
            shown,
            [
                ("b", "c", "isbn"),
                ("a", "b", "title_and_author"),
                ("a", "c", "title"),
                ("c", "d", "title")
            ]
        );
        let settled = HashSet::from([("b".to_owned(), "c".to_owned())]);
        assert!(
            pairs(&entries, &settled, &[])
                .iter()
                .all(|p| (p.a.as_str(), p.b.as_str()) != ("b", "c"))
        );
        let file = pairs(&entries, &HashSet::new(), &[("a".into(), "d".into())]);
        assert_eq!(file[0].confidence, Confidence::File);
    }
}
