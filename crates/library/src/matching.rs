use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use unicode_general_category::{GeneralCategory as G, get_general_category};
use unicode_normalization::UnicodeNormalization as _;
use wordperch_core::utf16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Confidence {
    File,
    Isbn,
    TitleAndAuthor,
    Title,
}

impl Confidence {
    pub const fn reason(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Isbn => "isbn",
            Self::TitleAndAuthor => "title_and_author",
            Self::Title => "title",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub work: String,
    pub title: String,
    pub isbn: Option<String>,
    pub writers: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pair {
    pub a: String,
    pub b: String,
    pub confidence: Confidence,
}

pub fn utf16_cmp(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

pub fn isbn13(raw: Option<&str>) -> Option<String> {
    let s: Vec<char> = raw?
        .chars()
        .filter(|&c| is_digit(c) || c == 'X' || c == 'x')
        .map(|c| if c == 'x' { 'X' } else { c })
        .collect();
    match s.len() {
        10 => from_isbn10(&s),
        13 => {
            let (head, _) = s.split_at_checked(3)?;
            let (last, body) = s.split_last()?;
            let prefixed = head == ['9', '7', '8'] || head == ['9', '7', '9'];
            let valid = s.iter().all(|&c| is_digit(c)) && prefixed && digit_value(*last) == check13(body);
            valid.then(|| s.iter().collect())
        }
        _ => None,
    }
}

fn from_isbn10(s: &[char]) -> Option<String> {
    let nine = s.get(..9)?;
    if !nine.iter().all(|&c| is_digit(c)) {
        return None;
    }
    let mut sum = 0;
    for (weight, &c) in (1..=10).rev().zip(s) {
        sum += weight * if c == 'X' { 10 } else { digit_value(c)? };
    }
    if sum % 11 != 0 {
        return None;
    }
    let body: Vec<char> = "978".chars().chain(nine.iter().copied()).collect();
    let check = check13(&body)?;
    Some(body.iter().collect::<String>() + &check.to_string())
}

fn is_digit(c: char) -> bool {
    c.len_utf16() == 1 && get_general_category(c) == G::DecimalNumber
}

fn digit_value(c: char) -> Option<u32> {
    if !is_digit(c) {
        return None;
    }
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

fn word(c: char) -> bool {
    c == '_' || letter(c) || get_general_category(c) == G::DecimalNumber
}

static FORMAT: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"[\[(](?:epub|pdf|cbz|cbr|cb7|mobi|azw3?|kepub|txt|audiobook|ebook|e-book)[\])]")
        .unwrap_or_else(|_| unreachable!("a fixed pattern"))
});

fn without_and(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        let before = i.checked_sub(1).and_then(|at| chars.get(at)).is_none_or(|&b| !word(b));
        let after = chars.get(i + 3).is_none_or(|&c| !word(c));
        if before && after && chars.get(i..).is_some_and(|rest| rest.starts_with(&['a', 'n', 'd'])) {
            out.push(' ');
            i += 3;
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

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
    let plain = utf16::trim(&spaced);
    let plain = ["the ", "a ", "an "]
        .iter()
        .find_map(|article| plain.strip_prefix(article))
        .unwrap_or(plain);
    collapse_spaces(plain)
}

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

pub fn family_names(writers: &[String]) -> HashSet<String> {
    writers
        .iter()
        .filter_map(|name| {
            let family = match name.split_once(',') {
                Some((before, _)) => before,
                None => utf16::trim(name).rsplit(java_space).next().unwrap_or_default(),
            };
            let key = title_key(family);
            let last = key.rsplit(' ').next().unwrap_or_default();
            (!last.is_empty()).then(|| last.to_owned())
        })
        .collect()
}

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
        each_pair(&same, |x, y| offer(x, y, Confidence::Isbn));
    }
    let titled = entries
        .iter()
        .map(|e| (title_key(&e.title), e))
        .filter(|(k, _)| !k.is_empty());
    for same in groups(titled) {
        each_pair(&same, |x, y| {
            if let Some(confidence) = by_title(x, y) {
                offer(x, y, confidence);
            }
        });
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

fn each_pair<'a>(same: &[&'a Entry], mut visit: impl FnMut(&'a Entry, &'a Entry)) {
    for (i, &x) in same.iter().enumerate() {
        for &y in same.iter().skip(i + 1) {
            visit(x, y);
        }
    }
}

fn by_title(x: &Entry, y: &Entry) -> Option<Confidence> {
    let x = family_names(&x.writers);
    let y = family_names(&y.writers);
    if !x.is_empty() && !y.is_empty() && !x.is_disjoint(&y) {
        Some(Confidence::TitleAndAuthor)
    } else if x.is_empty() || y.is_empty() {
        Some(Confidence::Title)
    } else {
        None
    }
}

fn groups<'a>(keyed: impl Iterator<Item = (String, &'a Entry)>) -> Vec<Vec<&'a Entry>> {
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<Vec<&Entry>> = Vec::new();
    for (key, entry) in keyed {
        let at = *index.entry(key).or_insert_with(|| {
            out.push(Vec::new());
            out.len() - 1
        });
        if let Some(group) = out.get_mut(at) {
            group.push(entry);
        }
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
    fn isbns_are_read_and_checked() {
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
