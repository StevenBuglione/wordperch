use super::phrases::{COURTESIES, FILLERS};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Word {
    pub(super) text: String,
    pub(super) end: usize,
}

const fn unaccented(letter: char) -> char {
    match letter {
        'á' | 'à' | 'â' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ñ' => 'n',
        other => other,
    }
}

pub(super) fn clauses(line: &str) -> Vec<Word> {
    let mut words = Vec::new();
    let mut text = String::new();
    let mut end = 0;
    for (at, letter) in line.char_indices() {
        if letter.is_alphanumeric() {
            text.extend(letter.to_lowercase().map(unaccented));
            end = at + letter.len_utf8();
        } else if !matches!(letter, '\'' | '’' | '\u{300}'..='\u{36f}') {
            close(&mut words, &mut text, end);
        }
    }
    close(&mut words, &mut text, end);
    words
}

fn close(words: &mut Vec<Word>, text: &mut String, end: usize) {
    if text.is_empty() {
        return;
    }
    let text = std::mem::take(text);
    if !FILLERS.contains(&text.as_str()) {
        words.push(Word { text, end });
    }
}

fn starts(words: &[Word], phrase: &str) -> Option<usize> {
    let count = phrase.split(' ').count();
    let said = words.get(..count)?.iter().map(|word| word.text.as_str());
    said.eq(phrase.split(' ')).then_some(count)
}

pub(super) fn plain(mut words: &[Word]) -> &[Word] {
    loop {
        let before = words.len();
        for courtesy in COURTESIES {
            if let Some(count) = starts(words, courtesy) {
                words = words.get(count..).unwrap_or_default();
            }
            let tail = words.len().saturating_sub(courtesy.split(' ').count());
            if starts(words.get(tail..).unwrap_or_default(), courtesy).is_some() {
                words = words.get(..tail).unwrap_or_default();
            }
        }
        if words.len() == before {
            return words;
        }
    }
}

const UNITS: [&[&str]; 30] = [
    &["one", "a", "an", "un", "una", "uno"],
    &["two", "dos"],
    &["three", "tres"],
    &["four", "cuatro"],
    &["five", "cinco"],
    &["six", "seis"],
    &["seven", "siete"],
    &["eight", "ocho"],
    &["nine", "nueve"],
    &["ten", "diez"],
    &["eleven", "once"],
    &["twelve", "doce"],
    &["thirteen", "trece"],
    &["fourteen", "catorce"],
    &["fifteen", "quince"],
    &["sixteen", "dieciseis"],
    &["seventeen", "diecisiete"],
    &["eighteen", "dieciocho"],
    &["nineteen", "diecinueve"],
    &["twenty", "veinte"],
    &["veintiuno"],
    &["veintidos"],
    &["veintitres"],
    &["veinticuatro"],
    &["veinticinco"],
    &["veintiseis"],
    &["veintisiete"],
    &["veintiocho"],
    &["veintinueve"],
    &["thirty", "treinta"],
];

const TENS: [(&[&str], u32); 8] = [
    (&["twenty"], 20),
    (&["thirty", "treinta"], 30),
    (&["forty", "cuarenta"], 40),
    (&["fifty", "cincuenta"], 50),
    (&["sixty", "sesenta"], 60),
    (&["seventy", "setenta"], 70),
    (&["eighty", "ochenta"], 80),
    (&["ninety", "noventa"], 90),
];

const ORDINALS: [&[&str]; 12] = [
    &["first", "primer", "primero"],
    &["second", "segundo"],
    &["third", "tercer", "tercero"],
    &["fourth", "cuarto"],
    &["fifth", "quinto"],
    &["sixth", "sexto"],
    &["seventh", "septimo"],
    &["eighth", "octavo"],
    &["ninth", "noveno"],
    &["tenth", "decimo"],
    &["eleventh", "undecimo"],
    &["twelfth", "duodecimo"],
];

fn position(lists: &[&[&str]], word: &str) -> Option<u32> {
    let at = lists.iter().position(|names| names.contains(&word))?;
    u32::try_from(at + 1).ok()
}

pub(super) fn number(words: &[Word]) -> Option<(u32, usize)> {
    let first = words.first()?.text.as_str();
    if first.len() <= 3
        && let Ok(digits) = first.parse::<u32>()
    {
        return Some((digits, 1));
    }
    if let Some((_, tens)) = TENS.iter().find(|(names, _)| names.contains(&first)) {
        let after = words.get(1).map(|word| word.text.as_str());
        let (unit, used) = match after {
            Some("y") => (words.get(2).map(|word| word.text.as_str()), 3),
            other => (other, 2),
        };
        let unit = unit.filter(|unit| !matches!(*unit, "a" | "an" | "un" | "una"));
        let unit = unit.and_then(|unit| position(&UNITS, unit)).filter(|unit| *unit < 10);
        return Some(unit.map_or((*tens, 1), |unit| (tens + unit, used)));
    }
    position(&UNITS, first).map(|number| (number, 1))
}

pub(super) fn ordinal(words: &[Word]) -> Option<(u32, usize)> {
    position(&ORDINALS, &words.first()?.text).map(|number| (number, 1))
}

fn roman(text: &str) -> Option<u32> {
    let value = |letter| match letter {
        'i' => Some(1),
        'v' => Some(5),
        'x' => Some(10),
        'l' => Some(50),
        'c' => Some(100),
        _ => None,
    };
    let digits: Vec<u32> = text.chars().map(value).collect::<Option<_>>()?;
    let mut total = 0;
    for (at, digit) in digits.iter().enumerate() {
        let smaller = digits.get(at + 1).is_some_and(|next| next > digit);
        total = if smaller {
            total - i64::from(*digit)
        } else {
            total + i64::from(*digit)
        };
    }
    u32::try_from(total).ok().filter(|total| *total > 0)
}

pub(in crate::voice) fn heading_number(text: &str) -> Option<u32> {
    let words = clauses(text);
    let (first, after) = words.split_first()?;
    if !matches!(first.text.as_str(), "chapter" | "capitulo") {
        return None;
    }
    roman(&after.first()?.text)
        .or_else(|| number(after).map(|(number, _)| number))
        .or_else(|| ordinal(after).map(|(number, _)| number))
}
