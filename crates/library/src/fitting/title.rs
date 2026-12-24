use crate::matching::title_key;

const VOLUME_WORDS: [&str; 14] = [
    "volume", "vol", "book", "part", "chapter", "issue", "number", "no", "tome", "band", "teil", "tomo", "episode",
    "season",
];
const NUMBER_WORDS: [&str; 12] = [
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
];
const OTHER_BOOK_WORDS: [&str; 14] = [
    "omnibus",
    "boxed",
    "box",
    "bundle",
    "collection",
    "complete",
    "abridged",
    "sample",
    "excerpt",
    "preview",
    "summary",
    "guide",
    "workbook",
    "companion",
];
const SERIES_WORDS: [&str; 9] = [
    "series", "saga", "trilogy", "quartet", "cycle", "novels", "books", "sequence", "duology",
];
const SPLITS: [&str; 6] = [": ", " - ", " \u{2013} ", " \u{2014} ", " (", "; "];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Alike {
    Same,
    WithoutSubtitle,
}

fn halves(title: &str) -> (&str, Option<&str>) {
    SPLITS
        .iter()
        .filter_map(|split| title.split_once(split))
        .filter(|(main, rest)| !title_key(main).is_empty() && !title_key(rest).is_empty())
        .min_by_key(|(main, _)| main.len())
        .map_or((title, None), |(main, rest)| (main, Some(rest)))
}

fn counts(word: &str) -> bool {
    word.chars().all(|c| c.is_ascii_digit())
        || NUMBER_WORDS.contains(&word)
        || (word.len() < 6 && word.chars().all(|c| matches!(c, 'i' | 'v' | 'x')))
}

fn is_year(word: &str) -> bool {
    word.len() == 4 && word.chars().all(|c| c.is_ascii_digit())
}

fn tells_books_apart(subtitle: &str) -> bool {
    title_key(subtitle)
        .split(' ')
        .any(|word| counts(word) || VOLUME_WORDS.contains(&word) || OTHER_BOOK_WORDS.contains(&word))
}

pub(super) fn says_nothing(title: &str) -> bool {
    let key = title_key(title);
    key.split(' ')
        .all(|word| (counts(word) && !is_year(word)) || VOLUME_WORDS.contains(&word))
}

pub(super) fn alike(a: &str, b: &str) -> Option<Alike> {
    let (whole_a, whole_b) = (title_key(a), title_key(b));
    if whole_a.is_empty() || whole_b.is_empty() {
        return None;
    }
    if whole_a == whole_b {
        return Some(Alike::Same);
    }
    let ((main_a, rest_a), (main_b, rest_b)) = (halves(a), halves(b));
    let rest = match (rest_a, rest_b) {
        (Some(rest), None) | (None, Some(rest)) => rest,
        _ => return None,
    };
    (title_key(main_a) == title_key(main_b) && !tells_books_apart(rest)).then_some(Alike::WithoutSubtitle)
}

pub(super) fn series_core(name: &str) -> String {
    let key = title_key(name);
    let mut words = key.split(' ').collect::<Vec<_>>();
    while words.len() > 1 && words.last().is_some_and(|last| SERIES_WORDS.contains(last)) {
        words.pop();
    }
    words.join(" ")
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split_inclusive(|c: char| c.is_whitespace() || matches!(c, ':' | ',' | '#' | '(' | ')'))
}

pub(super) fn number_after(title: &str, series: &str) -> Option<f64> {
    let series = series_core(series);
    if series.is_empty() {
        return None;
    }
    let mut read = 0;
    words(title).find_map(|word| {
        read += word.len();
        let (before, rest) = title.split_at_checked(read)?;
        (series_core(before) == series).then(|| leading_number(rest)).flatten()
    })
}

fn leading_number(text: &str) -> Option<f64> {
    let introduces = |word: &String| VOLUME_WORDS.contains(&word.as_str()) || SERIES_WORDS.contains(&word.as_str());
    let first = words(text)
        .map(bare)
        .filter(|word| !word.is_empty())
        .find(|word| !introduces(word))?;
    figure(&first)
}

fn bare(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()
}

fn figure(word: &str) -> Option<f64> {
    let digits = word.chars().next()?.is_ascii_digit() && word.chars().all(|c| c.is_ascii_digit() || c == '.');
    if digits {
        return word.parse().ok().filter(|n: &f64| (0.0..1000.0).contains(n));
    }
    let at = NUMBER_WORDS.iter().position(|known| *known == word)?;
    u32::try_from(at + 1).ok().map(f64::from)
}
