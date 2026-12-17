//! The names in what the reader has read (Kotlin `assistant/Xray.kt`'s `NameIndex`): capitalised runs, merged so
//! "Duncan" counts for "Duncan Idaho" when that's the only Duncan, each a person or a place.

use std::collections::{HashMap, HashSet};

use super::scope::Passage;
use super::text::{boundary, cp_at, is, is_letter, is_lower, is_upper, string, trim_end};
use crate::kotlin;

const NOT_NAMES: &[&str] = &[
    "The",
    "A",
    "An",
    "And",
    "But",
    "Or",
    "So",
    "Yet",
    "For",
    "Nor",
    "If",
    "Then",
    "When",
    "While",
    "Where",
    "What",
    "Who",
    "Why",
    "How",
    "He",
    "She",
    "It",
    "They",
    "We",
    "I",
    "You",
    "His",
    "Her",
    "Its",
    "Their",
    "Our",
    "My",
    "Your",
    "This",
    "That",
    "These",
    "Those",
    "There",
    "Here",
    "Now",
    "Not",
    "No",
    "Yes",
    "Oh",
    "Ah",
    "Well",
    "Still",
    "Just",
    "Even",
    "After",
    "Before",
    "Once",
    "As",
    "At",
    "In",
    "On",
    "Of",
    "To",
    "By",
    "With",
    "From",
    "Into",
    "Over",
    "Under",
    "Out",
    "Up",
    "Down",
    "All",
    "Some",
    "Every",
    "Each",
    "Both",
    "Many",
    "Much",
    "More",
    "Most",
    "Only",
    "Other",
    "Another",
    "Such",
    "Perhaps",
    "Chapter",
    "Part",
    "Book",
    "Prologue",
    "Epilogue",
    "Contents",
    "Mr",
    "Mrs",
    "Ms",
    "Miss",
    "Sir",
    "Lady",
    "Lord",
    "Dr",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
    "God",
    "Let",
    "Did",
    "Do",
    "Does",
    "Was",
    "Were",
    "Is",
    "Are",
    "Had",
    "Has",
    "Have",
    "Would",
    "Could",
    "Should",
    "Will",
    "Can",
    "Must",
    "Maybe",
    "Because",
    "Though",
    "Although",
    "Again",
    "Above",
    "Below",
    "Through",
    "Without",
    "Within",
    "Behind",
    "Beyond",
    "Around",
    "Along",
    "Across",
    "Near",
    "Inside",
    "Outside",
    "Upon",
    "Since",
    "Until",
    "Till",
    "Whatever",
    "Whoever",
    "Which",
    "Whose",
    "Whom",
    "Good",
    "Thank",
    "Thanks",
    "Please",
    "Sorry",
    "Hello",
    "Goodbye",
    "Never",
    "Always",
    "Sometimes",
    "Nothing",
    "Everything",
    "Someone",
    "Something",
    "Everyone",
    "Anyone",
    "Nobody",
    "Somebody",
    "One",
    "Two",
    "Three",
    "First",
    "Last",
    "Next",
];

const PLACE_WORDS: &[&str] = &[
    "in", "at", "from", "into", "to", "across", "through", "towards", "toward", "near", "of", "around", "beyond",
    "reach", "reached", "left", "visit", "visited",
];

/// The small words a name may hold ("Isle of Skye"), never ending one.
const SMALL: &[&str] = &["of", "de", "van", "von", "al", "the"];

/// What may end a sentence before a capitalised word.
const OPENERS: &[char] = &['.', '!', '?', '"', '“', '”', '\'', '‘', '’', ':', '—'];

fn not_name(word: &str) -> bool {
    NOT_NAMES.contains(&word)
}

/// `[\p{Ll}'’-]`.
fn tail(cp: u32) -> bool {
    is_lower(cp) || cp == u32::from('\'') || cp == u32::from('’') || cp == u32::from('-')
}

/// Where `\p{Lu}[\p{Ll}'’-]+` can end when it starts at `i`, longest first.
fn word_ends(text: &[u16], i: usize) -> Vec<usize> {
    if i >= text.len() {
        return Vec::new();
    }
    let (cp, width) = cp_at(text, i);
    if !is_upper(cp) {
        return Vec::new();
    }
    let mut ends = Vec::new();
    let mut j = i + width;
    while j < text.len() {
        let (cp, width) = cp_at(text, j);
        if !tail(cp) {
            break;
        }
        j += width;
        ends.push(j);
    }
    ends.reverse();
    ends
}

/// `(?:[ ](?:word|of|de|van|von|al|the)){0,3}(?![\p{L}])` from `at`, after `reps` repetitions: where the run ends.
fn rest(text: &[u16], at: usize, reps: usize) -> Option<usize> {
    if reps < 3 && text.get(at) == Some(&0x20) {
        for end in word_ends(text, at + 1) {
            if let Some(found) = rest(text, end, reps + 1) {
                return Some(found);
            }
        }
        for small in SMALL {
            let end = at + 1 + small.len();
            if text.get(at + 1..end).is_some_and(|w| is(w, small))
                && let Some(found) = rest(text, end, reps + 1)
            {
                return Some(found);
            }
        }
    }
    (at >= text.len() || !is_letter(cp_at(text, at).0)).then_some(at)
}

/// `(?<![\p{L}'’])` at `i`. Half a surrogate pair before is no letter.
fn opens_here(text: &[u16], i: usize) -> bool {
    let Some(&before) = i.checked_sub(1).and_then(|b| text.get(b)) else {
        return true;
    };
    (0xD800..=0xDFFF).contains(&before)
        || !(is_letter(u32::from(before)) || before == u16::from(b'\'') || before == 0x2019)
}

/// Every non-overlapping match of the name pattern, as `findAll` finds them.
pub(crate) fn name_runs(text: &[u16]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0;
    'next: while i < text.len() {
        if opens_here(text, i) {
            for end in word_ends(text, i) {
                if let Some(found) = rest(text, end, 0) {
                    out.push((i, found));
                    i = found;
                    continue 'next;
                }
            }
        }
        i += 1;
    }
    out
}

/// `\b\p{Ll}[\p{Ll}'’-]+\b`: the everyday words.
fn lower_words(text: &[u16]) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    'next: while i < text.len() {
        let (cp, width) = cp_at(text, i);
        if is_lower(cp) && boundary(text, i) {
            let mut ends = Vec::new();
            let mut j = i + width;
            while j < text.len() {
                let (cp, width) = cp_at(text, j);
                if !tail(cp) {
                    break;
                }
                j += width;
                ends.push(j);
            }
            if let Some(&end) = ends.iter().rev().find(|&&e| boundary(text, e)) {
                out.push(string(&text[i..end]));
                i = end;
                continue 'next;
            }
        }
        i += 1;
    }
    out
}

/// `[\p{L}]+$` in `lead`, lower-cased: the word before a name.
fn word_before(lead: &[u16]) -> Option<String> {
    let end = match lead.last() {
        Some(0x85) => lead.len() - 1,
        _ => lead.len(),
    };
    let mut start = end;
    while start > 0 {
        let back = if start >= 2
            && (0xDC00..=0xDFFF).contains(&lead[start - 1])
            && (0xD800..=0xDBFF).contains(&lead[start - 2])
        {
            2
        } else {
            1
        };
        if !is_letter(cp_at(lead, start - back).0) {
            break;
        }
        start -= back;
    }
    (start < end).then(|| string(&lead[start..end]).to_lowercase())
}

/// One name found in a passage: where, and the word before it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub name: String,
    pub passage: usize,
    pub at: usize,
    pub before: Option<String>,
}

struct Run {
    passage: usize,
    at: usize,
    words: Vec<String>,
    opens: bool,
    before: Option<String>,
}

/// `NameIndex`.
#[derive(Debug, Clone)]
pub struct NameIndex {
    pub hits: Vec<Hit>,
    places: HashSet<String>,
}

impl NameIndex {
    pub fn new(passages: &[Passage]) -> Self {
        let mut lower_seen = HashSet::new();
        let mut mid_sentence = HashSet::new();
        let mut runs = Vec::new();
        for (pi, p) in passages.iter().enumerate() {
            lower_seen.extend(lower_words(&p.text));
            for (start, end) in name_runs(&p.text) {
                let mut name = string(&p.text[start..end]);
                while let Some((rest, last)) = name.rsplit_once(' ')
                    && SMALL.contains(&last)
                {
                    name = rest.to_owned();
                }
                let lead = trim_end(&p.text[..start]);
                let opens = lead
                    .last()
                    .is_none_or(|&u| char::from_u32(u32::from(u)).is_some_and(|c| OPENERS.contains(&c)));
                let before = if opens { None } else { word_before(lead) };
                let words: Vec<String> = name.split(' ').map(str::to_owned).collect();
                if !opens {
                    mid_sentence.extend(words.iter().cloned());
                }
                runs.push(Run {
                    passage: pi,
                    at: start,
                    words,
                    opens,
                    before,
                });
            }
        }
        let raw = Self::raw(runs, &mid_sentence);
        let counted: Vec<Hit> = raw
            .into_iter()
            .filter(|h| h.name.contains(' ') || !lower_seen.contains(&h.name.to_lowercase()))
            .collect();
        let hits = merged(counted);
        let places = places(&hits);
        NameIndex { hits, places }
    }

    /// The runs that are names: a sentence's first word only if it's also capitalised mid-sentence somewhere.
    fn raw(runs: Vec<Run>, mid_sentence: &HashSet<String>) -> Vec<Hit> {
        let mut raw = Vec::new();
        for run in runs {
            let mut words = run.words.as_slice();
            let mut at = run.at;
            if run.opens && (not_name(&words[0]) || !mid_sentence.contains(&words[0])) {
                at += kotlin::utf16_len(&words[0]) + 1;
                words = &words[1..];
            }
            let name = words.join(" ");
            if kotlin::utf16_len(&name) < 2 || not_name(&name) {
                continue;
            }
            raw.push(Hit {
                name,
                passage: run.passage,
                at,
                before: run.before,
            });
        }
        raw
    }

    /// "person" or "place".
    pub fn kind(&self, name: &str) -> &'static str {
        if self.places.contains(name) { "place" } else { "person" }
    }
}

/// "Duncan" joins "Duncan Idaho" when only one longer name (met twice or more) starts or ends with it.
fn merged(counted: Vec<Hit>) -> Vec<Hit> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for h in counted.iter().filter(|h| h.name.contains(' ')) {
        *counts.entry(h.name.as_str()).or_default() += 1;
    }
    let longer: Vec<String> = counts
        .into_iter()
        .filter(|&(_, n)| n >= 2)
        .map(|(name, _)| name.to_owned())
        .collect();
    counted
        .into_iter()
        .map(|h| {
            if h.name.contains(' ') {
                return h;
            }
            let mut owners = longer.iter().filter(|l| {
                let mut words = l.split(' ');
                words.next() == Some(h.name.as_str()) || l.rsplit(' ').next() == Some(h.name.as_str())
            });
            match (owners.next(), owners.next()) {
                (Some(owner), None) => Hit {
                    name: owner.clone(),
                    ..h
                },
                _ => h,
            }
        })
        .collect()
}

/// A name is a place when more than half its mentions (two or more) follow a word like "in" or "visited".
fn places(hits: &[Hit]) -> HashSet<String> {
    let mut tally: HashMap<&str, (usize, usize)> = HashMap::new();
    for h in hits {
        let (all, placed) = tally.entry(h.name.as_str()).or_default();
        *all += 1;
        if h.before.as_deref().is_some_and(|b| PLACE_WORDS.contains(&b)) {
            *placed += 1;
        }
    }
    tally
        .into_iter()
        .filter(|&(_, (all, placed))| placed * 2 > all && all >= 2)
        .map(|(name, _)| name.to_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reading::units;

    #[test]
    fn runs_backtrack_as_java_does() {
        let runs = |s: &str| {
            let text = units(s);
            name_runs(&text)
                .into_iter()
                .map(|(a, b)| string(&text[a..b]))
                .collect::<Vec<_>>()
        };
        assert_eq!(runs("Mara-Jo met Isle of Skye theory"), ["Mara", "Jo", "Isle of Skye"]);
        assert_eq!(
            runs("Mara theory, Mara alright. O'Neil O’neil"),
            ["Mara", "Mara", "O’neil"]
        );
        assert_eq!(runs("aMara MaRa Jory Bell Ann Lee Kim"), ["Jory Bell Ann Lee", "Kim"]);
        assert_eq!(lower_words(&units("don't mara- x")), ["don't", "mara"]);
        assert_eq!(word_before(&units("went to")).as_deref(), Some("to"));
        assert_eq!(word_before(&units("went 2")), None);
    }
}
