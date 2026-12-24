use std::collections::HashSet;

const SHORTEST_NAME: usize = 3;
const SMALL: [(&str, u64); 28] = [
    ("two", 2),
    ("three", 3),
    ("four", 4),
    ("five", 5),
    ("six", 6),
    ("seven", 7),
    ("eight", 8),
    ("nine", 9),
    ("ten", 10),
    ("eleven", 11),
    ("twelve", 12),
    ("thirteen", 13),
    ("fourteen", 14),
    ("fifteen", 15),
    ("sixteen", 16),
    ("seventeen", 17),
    ("eighteen", 18),
    ("nineteen", 19),
    ("twenty", 20),
    ("thirty", 30),
    ("forty", 40),
    ("fifty", 50),
    ("sixty", 60),
    ("seventy", 70),
    ("eighty", 80),
    ("ninety", 90),
    ("hundred", 100),
    ("thousand", 1_000),
];

#[derive(Debug, PartialEq, Eq, Hash)]
struct Counted {
    value: u64,
    what: String,
}

struct Said {
    counted: Counted,
    digits: bool,
}

fn tokens(text: &str) -> Vec<String> {
    let digits = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
    let (mut out, mut word) = (Vec::new(), String::new());
    let mut rest = text.chars().peekable();
    while let Some(c) = rest.next() {
        if c.is_alphanumeric() {
            word.extend(c.to_lowercase());
        } else if c != ',' || !digits(word.chars().last()) || !digits(rest.peek().copied()) {
            out.push(std::mem::take(&mut word));
            if matches!(c, '.' | ',' | ';' | ':' | '!' | '?') {
                out.push(String::new());
            }
        }
    }
    out.push(word);
    out.dedup_by(|a, b| a.is_empty() && b.is_empty());
    out
}

fn value(word: &str) -> Option<u64> {
    let named = SMALL.iter().find(|(name, _)| *name == word).map(|(_, value)| *value);
    named.or_else(|| word.parse().ok())
}

fn joined(whole: u64, next: u64) -> Option<u64> {
    match next {
        100 | 1_000 if whole < next => whole.checked_mul(next),
        1..=9 if whole >= 20 && whole.is_multiple_of(10) => whole.checked_add(next),
        10..=99 if whole >= 100 && whole.is_multiple_of(100) => whole.checked_add(next),
        _ => None,
    }
}

fn counted(text: &str) -> Vec<Said> {
    let words: Vec<String> = tokens(text);
    let mut words = words.iter().map(String::as_str).peekable();
    let mut found = Vec::new();
    while let Some(word) = words.next() {
        let Some(mut whole) = value(word) else {
            continue;
        };
        while let Some(more) = words.peek() {
            let next = if *more == "one" { Some(1) } else { value(more) };
            let Some(sum) = next.and_then(|next| joined(whole, next)) else {
                break;
            };
            whole = sum;
            words.next();
        }
        let what = words.peek().map_or("", |next| next.trim_end_matches('s'));
        found.push(Said {
            counted: Counted {
                value: whole,
                what: what.to_owned(),
            },
            digits: word.bytes().all(|byte| byte.is_ascii_digit()),
        });
    }
    found
}

fn raised(word: &str) -> bool {
    word.chars().next().is_some_and(char::is_uppercase)
}

fn names(text: &str) -> Vec<String> {
    let (mut fresh, mut word, mut found) = (true, String::new(), Vec::new());
    for c in text.chars().chain(['\n']) {
        if c.is_alphanumeric() {
            word.push(c);
            continue;
        }
        if raised(&word) && !fresh && word.chars().count() >= SHORTEST_NAME {
            found.push(word.to_lowercase());
        }
        if !word.is_empty() {
            fresh = false;
            word.clear();
        }
        fresh |= matches!(c, '.' | '!' | '?' | ':' | '"' | '\u{201c}' | '\u{2018}');
    }
    found
}

pub(crate) struct Facts {
    chapters: u64,
    counted: HashSet<Counted>,
    values: HashSet<u64>,
    words: HashSet<String>,
    common: HashSet<String>,
}

impl Facts {
    pub(crate) fn new<'a>(known: impl Iterator<Item = &'a str>, chapters: u64) -> Self {
        let mut facts = Self {
            chapters,
            counted: HashSet::new(),
            values: HashSet::new(),
            words: HashSet::new(),
            common: HashSet::new(),
        };
        for text in known {
            for said in counted(text) {
                facts.values.insert(said.counted.value);
                facts.counted.insert(said.counted);
            }
            facts.words.extend(tokens(text));
            let common = text.split(|c: char| !c.is_alphanumeric()).filter(|word| !raised(word));
            facts.common.extend(common.map(str::to_owned));
        }
        facts
    }

    pub(crate) fn names_in(&self, title: &str) -> Vec<String> {
        let words = title.split(|c: char| !c.is_alphanumeric());
        words
            .filter(|word| raised(word) && word.chars().count() >= SHORTEST_NAME)
            .filter(|word| !self.common.contains(&word.to_lowercase()))
            .map(str::to_owned)
            .collect()
    }

    pub(crate) fn numbers_are_known(&self, text: &str) -> bool {
        counted(text).iter().all(|said| {
            let value = said.counted.value;
            self.values.contains(&value) || (said.digits && (1..=self.chapters).contains(&value))
        })
    }

    pub(crate) fn a_question_is_true(&self, text: &str) -> bool {
        let numbers = counted(text).into_iter().all(|Said { counted: found, .. }| {
            if found.what.is_empty() {
                self.values.contains(&found.value)
            } else {
                self.counted.contains(&found)
            }
        });
        numbers && names(text).iter().all(|name| self.words.contains(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const READ: &str = "At a minute to six Mr Finch held out the rope. The six o'clock bell had rung for forty-one \
        years, some 15,000 turns. Two brothers left in 1987.";

    #[test]
    fn a_question_says_a_time_a_count_and_a_name_as_the_book_does() {
        let facts = Facts::new([READ].into_iter(), 3);
        for text in [
            "Why does Mr Finch hold it out at a minute to six?",
            "What do forty-one years of ringing leave behind?",
            "What do 41 years of ringing leave behind?",
            "Would you count fifteen thousand turns?",
            "What happened to the brothers in 1987?",
            "Who is the six o'clock bell for?",
        ] {
            assert!(facts.a_question_is_true(text), "{text}");
        }
        for text in [
            "What do you make of the way he holds it out at six minutes to go?",
            "What do forty years of ringing leave behind?",
            "Would you hold it as Mr Marsh does?",
            "What happened in 1978?",
        ] {
            assert!(!facts.a_question_is_true(text), "{text}");
        }
    }

    #[test]
    fn a_note_may_count_differently_but_only_with_numbers_the_book_gives() {
        let facts = Facts::new([READ].into_iter(), 3);
        assert!(facts.numbers_are_known("He has rung it for forty-one long years. The two of them left."));
        assert!(facts.numbers_are_known("In chapter 3 he offers her the rope."));
        assert!(!facts.numbers_are_known("In chapter 4 he offers her the rope."));
        assert!(!facts.numbers_are_known("He has rung it for forty-three years."));
    }
}
