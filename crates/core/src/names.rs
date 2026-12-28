mod fold;
mod people;
mod shown;

pub use fold::{fold, plain, spaced};
pub use people::{People, people};
pub use shown::{Shown, shown};

const PARTICLES: [&str; 22] = [
    "af", "da", "das", "de", "del", "della", "den", "der", "di", "dos", "du", "el", "ibn", "la", "le", "ten", "ter",
    "van", "von", "zu", "zum", "zur",
];
const SUFFIXES: [&str; 7] = ["jr", "sr", "ii", "iii", "iv", "phd", "esq"];
const LONGEST_SUFFIX: usize = 3;
pub const OTHER_LETTER: char = '#';
const AFTER_Z: char = '~';
const LETTERS_COMPARED: usize = 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Given {
    Full(String),
    Initial(char),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Parts {
    pub given: Vec<Given>,
    pub surname: String,
    pub suffix: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Filed {
    pub key: String,
    pub letter: char,
}

pub fn without_roles(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut depth = 0_usize;
    for c in name.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    let kept = out.trim();
    if kept.is_empty() { name.trim() } else { kept }.to_owned()
}

fn suffix(word: &str) -> Option<String> {
    if word.chars().filter(|c| !matches!(c, '.' | ',')).count() > LONGEST_SUFFIX {
        return None;
    }
    let is_two_initials = word.trim_end_matches(['.', ',']).contains('.');
    let word: String = word
        .chars()
        .filter(|c| !matches!(c, '.' | ','))
        .flat_map(char::to_lowercase)
        .collect();
    (SUFFIXES.contains(&word.as_str()) && !(is_two_initials && word.len() == 2)).then_some(word)
}

fn particle(word: &str) -> bool {
    PARTICLES.iter().any(|known| word.eq_ignore_ascii_case(known))
}

fn given(words: &[&str]) -> Vec<Given> {
    let mut found = Vec::new();
    for piece in words
        .iter()
        .flat_map(|word| word.split('.'))
        .filter(|piece| !piece.is_empty())
    {
        let folded = fold(piece);
        let mut letters = folded.chars();
        match (letters.next(), letters.next()) {
            (Some(only), None) if only.is_alphabetic() && !ideograph(only) => found.push(Given::Initial(only)),
            (Some(_), _) => found.push(Given::Full(folded)),
            (None, _) => {}
        }
    }
    found
}

const fn ideograph(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}')
}

pub fn parts(name: &str) -> Parts {
    let name = without_roles(name);
    let pieces: Vec<&str> = name
        .split(',')
        .map(str::trim)
        .filter(|piece| !piece.is_empty())
        .collect();
    let mut ending = None;
    let mut pieces: Vec<Vec<&str>> = pieces
        .into_iter()
        .enumerate()
        .filter_map(|(at, piece)| {
            if at > 0
                && let Some(found) = suffix(piece)
            {
                ending = Some(found);
                return None;
            }
            Some(piece.split_whitespace().collect())
        })
        .collect();
    if pieces.len() > 1 {
        let surname = fold(&pieces.remove(0).join(" "));
        let mut rest = pieces.concat();
        ending = ending.or_else(|| last_suffix(&mut rest));
        return Parts {
            given: given(&rest),
            surname,
            suffix: ending,
        };
    }
    let mut words = pieces.pop().unwrap_or_default();
    ending = ending.or_else(|| last_suffix(&mut words));
    let (first, family) = words.split_at(surname_at(&words));
    Parts {
        given: given(first),
        surname: if family.is_empty() {
            fold(&name)
        } else {
            fold(&family.join(" "))
        },
        suffix: ending,
    }
}

fn surname_at(words: &[&str]) -> usize {
    let mut start = words.len().saturating_sub(1);
    while start > 1 && words.get(start - 1).is_some_and(|word| particle(word)) {
        start -= 1;
    }
    if start == 1 && words.first().is_some_and(|word| particle(word)) && words.len() > 2 {
        return 0;
    }
    start
}

fn last_suffix(words: &mut Vec<&str>) -> Option<String> {
    let found = words.last().filter(|_| words.len() > 1).and_then(|word| suffix(word))?;
    words.pop();
    Some(found)
}

fn is_simple(word: &str) -> bool {
    word.chars()
        .all(|c| fold::is_plain_letter(c) || matches!(c, '.' | '-' | '\''))
        && word
            .split('.')
            .all(|piece| piece.is_empty() || piece.chars().any(fold::is_plain_letter))
        && word.chars().any(fold::is_plain_letter)
        && !word.eq_ignore_ascii_case("and")
}

fn simple_key(name: &str) -> Option<String> {
    let mut words: Vec<&str> = name.split_ascii_whitespace().collect();
    if words.is_empty() || !words.iter().all(|word| is_simple(word)) {
        return None;
    }
    let ending = last_suffix(&mut words);
    let (first, family) = words.split_at(surname_at(&words));
    let mut key = String::with_capacity(name.len() + 1);
    for word in family.iter().chain(first).copied().chain(ending.as_deref()) {
        if !key.is_empty() {
            key.push(' ');
        }
        fold::push_plain(&mut key, word);
    }
    Some(key)
}

pub fn filed(name: &str) -> Filed {
    filed_as(simple_key(name).unwrap_or_else(|| full_key(name)))
}

fn full_key(name: &str) -> String {
    let found = people(&[name]);
    if found.sure && found.names.len() == 1 {
        let parts = parts(name);
        let mut key = parts.surname;
        for given in parts.given {
            key.push(' ');
            match given {
                Given::Full(word) => key.push_str(&word),
                Given::Initial(letter) => key.push(letter),
            }
        }
        if let Some(suffix) = parts.suffix {
            key.push(' ');
            key.push_str(&suffix);
        }
        key
    } else {
        fold(name)
    }
}

pub fn filed_as(key: String) -> Filed {
    let letter = letter_of(&key);
    Filed { key, letter }
}

pub fn filed_title(title: &str) -> Filed {
    let folded = fold(title);
    let bare = ["the ", "an ", "a "]
        .iter()
        .find_map(|article| folded.strip_prefix(article))
        .map(str::to_owned);
    filed_as(bare.unwrap_or(folded))
}

pub fn letter_of(key: &str) -> char {
    key.chars()
        .next()
        .filter(char::is_ascii_alphabetic)
        .map_or(OTHER_LETTER, |letter| letter.to_ascii_uppercase())
}

impl Filed {
    pub const fn order(&self) -> (bool, &String) {
        (self.letter == OTHER_LETTER, &self.key)
    }

    pub fn sortable(self) -> String {
        let mut key = self.key;
        if key.len() > LETTERS_COMPARED
            && let Some((end, _)) = key.char_indices().nth(LETTERS_COMPARED)
        {
            key.truncate(end);
        }
        if self.letter == OTHER_LETTER {
            key.insert(0, AFTER_Z);
        }
        key
    }
}

#[cfg(test)]
mod tests;
