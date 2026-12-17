//! The patterns the assistant's rule-based turns read a query with (Kotlin `assistant/AssistantTurns.kt`): a reading
//! pace, a chapter number, a choice by number, and the words a grounded lookup searches for. Each is Java's `find`,
//! case-insensitive in ASCII only, with its backtracking.

use super::text::{ascii_ci_at, boundary, skip_spaces};

fn digits(text: &[u16], at: usize, most: usize) -> usize {
    text.get(at..).map_or(0, |rest| {
        rest.iter()
            .take(most)
            .take_while(|u| (0x30..=0x39).contains(*u))
            .count()
    })
}

/// `\d{least,most}\b` at `at`, greedy: the digits' end.
fn number_at(text: &[u16], at: usize, least: usize, most: usize) -> Option<usize> {
    (least..=digits(text, at, most))
        .rev()
        .map(|n| at + n)
        .find(|&end| boundary(text, end))
}

fn value(text: &[u16], from: usize, to: usize) -> Option<i32> {
    String::from_utf16(&text[from..to]).ok()?.parse().ok()
}

/// `(?:(?:set\s+pace|pace|wpm)\s*(?:to)?\s*(\d{2,4})|(\d{2,4})\s*wpm)\b` at `i`: the number's span.
fn pace_at(text: &[u16], i: usize) -> Option<(usize, usize)> {
    let keyword = if ascii_ci_at(text, i, "set") {
        let spaced = skip_spaces(text, i + 3);
        (spaced > i + 3 && ascii_ci_at(text, spaced, "pace")).then_some(spaced + 4)
    } else if ascii_ci_at(text, i, "pace") {
        Some(i + 4)
    } else if ascii_ci_at(text, i, "wpm") {
        Some(i + 3)
    } else {
        None
    };
    if let Some(after) = keyword {
        let spaced = skip_spaces(text, after);
        if ascii_ci_at(text, spaced, "to") {
            let at = skip_spaces(text, spaced + 2);
            if let Some(end) = number_at(text, at, 2, 4) {
                return Some((at, end));
            }
        }
        if let Some(end) = number_at(text, spaced, 2, 4) {
            return Some((spaced, end));
        }
    }
    (2..=digits(text, i, 4)).rev().find_map(|n| {
        let unit = skip_spaces(text, i + n);
        (ascii_ci_at(text, unit, "wpm") && boundary(text, unit + 3)).then_some((i, i + n))
    })
}

/// The pace a query asks for, within 60 to 2400 words a minute.
pub fn pace(query: &[u16]) -> Option<i32> {
    let (from, to) = (0..=query.len())
        .filter(|&i| boundary(query, i))
        .find_map(|i| pace_at(query, i))?;
    Some(value(query, from, to)?.clamp(60, 2400))
}

/// `(?i)\bchapter\s+(\d{1,3})\b`.
pub fn chapter(query: &[u16]) -> Option<i32> {
    (0..=query.len())
        .filter(|&i| boundary(query, i) && ascii_ci_at(query, i, "chapter"))
        .find_map(|i| {
            let at = skip_spaces(query, i + 7);
            if at == i + 7 {
                return None;
            }
            number_at(query, at, 1, 3).and_then(|end| value(query, at, end))
        })
}

const ORDINALS: [(&str, i32); 9] = [
    ("first", 1),
    ("1st", 1),
    ("one", 1),
    ("second", 2),
    ("2nd", 2),
    ("two", 2),
    ("third", 3),
    ("3rd", 3),
    ("three", 3),
];

/// `(first|1st|one|second|2nd|two|third|3rd|three|[1-9])\b` at `at`.
fn ordinal_at(text: &[u16], at: usize) -> Option<i32> {
    for (word, n) in ORDINALS {
        if ascii_ci_at(text, at, word) && boundary(text, at + word.len()) {
            return Some(n);
        }
    }
    let digit = *text.get(at)?;
    ((0x31..=0x39).contains(&digit) && boundary(text, at + 1)).then(|| i32::from(digit) - 0x30)
}

/// `(?i)\b(?:the\s+)?(first|…|[1-9])\b`: the option a reader picks by number.
pub fn ordinal(query: &[u16]) -> Option<i32> {
    (0..=query.len()).filter(|&i| boundary(query, i)).find_map(|i| {
        if ascii_ci_at(query, i, "the") {
            let at = skip_spaces(query, i + 3);
            if at > i + 3
                && let Some(n) = ordinal_at(query, at)
            {
                return Some(n);
            }
        }
        ordinal_at(query, i)
    })
}

/// Kotlin's `Char.equals(other, ignoreCase = true)` against an ASCII character: its two cases, and the characters
/// whose upper case is one of them (`ı`, `ſ`) or whose lower case is (`İ`, the Kelvin sign).
fn same_letter(unit: u16, ascii: u8) -> bool {
    let lower = ascii.to_ascii_lowercase();
    unit == u16::from(lower)
        || unit == u16::from(ascii.to_ascii_uppercase())
        || match lower {
            b'i' => unit == 0x130 || unit == 0x131,
            b's' => unit == 0x17F,
            b'k' => unit == 0x212A,
            _ => false,
        }
}

fn same_at(text: &[u16], at: usize, word: &str) -> bool {
    text.get(at..at + word.len())
        .is_some_and(|here| here.iter().zip(word.bytes()).all(|(&u, b)| same_letter(u, b)))
}

/// `contains(word, ignoreCase = true)` for an ASCII `word`.
pub fn contains_ignoring_case(text: &[u16], word: &str) -> bool {
    (0..=text.len()).any(|at| same_at(text, at, word))
}

/// `equals(word, ignoreCase = true)` for an ASCII `word`.
pub fn equals_ignoring_case(text: &[u16], word: &str) -> bool {
    text.len() == word.len() && same_at(text, 0, word)
}

/// Whether a reply to a pending choice cancels it: "cancel", or "never mind" anywhere.
pub fn cancels(query: &[u16]) -> bool {
    equals_ignoring_case(query, "cancel") || contains_ignoring_case(query, "never mind")
}

const LOOKUP_STOPWORDS: &[&str] = &[
    "the", "who", "what", "when", "where", "why", "how", "about", "does", "did", "was", "were", "are", "and", "for",
    "from", "with", "that", "this", "chapter", "tell",
];

/// The words a grounded lookup searches for: `[A-Za-z0-9]{3,}` in the lower-cased query, without the commonest.
pub fn lookup_terms(query: &str) -> Vec<String> {
    let lowered = query.to_lowercase();
    let mut terms: Vec<String> = Vec::new();
    for run in lowered.split(|c: char| !c.is_ascii_alphanumeric()) {
        if run.len() >= 3 && !LOOKUP_STOPWORDS.contains(&run) && !terms.iter().any(|t| t == run) {
            terms.push(run.to_owned());
        }
    }
    terms
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reading::units;

    #[test]
    fn patterns_match_as_java_s() {
        let pace = |s: &str| pace(&units(s));
        assert_eq!(pace("Set  pace to 300"), Some(300));
        assert_eq!(pace("pace 12345 then 250 WPM"), Some(250));
        assert_eq!(pace("pace tomorrow 30"), None);
        assert_eq!(pace("wpm 9999"), Some(2400));
        assert_eq!(pace("pace to40"), Some(60));
        let chapter = |s: &str| chapter(&units(s));
        assert_eq!(chapter("open CHAPTER 1234 or chapter 007"), Some(7));
        let ordinal = |s: &str| ordinal(&units(s));
        assert_eq!(ordinal("the second one"), Some(2));
        assert_eq!(ordinal("someone 12 x7 the 3rd"), Some(3));
        assert_eq!(ordinal("number 5"), Some(5));
        assert_eq!(
            lookup_terms("Who has the KEY? key, lantern-lit ab"),
            ["has", "key", "lantern", "lit"]
        );
    }
}
