use std::sync::LazyLock;

use regex::{Captures, Regex};

const HAN_DIGITS: &str = "〇一二三四五六七八九";
const ZEROS: [char; 7] = [
    '\u{660}', '\u{6f0}', '\u{e50}', '\u{ed0}', '\u{1040}', '\u{17e0}', '\u{ff10}',
];

static LABELLED: LazyLock<Option<Regex>> = LazyLock::new(|| {
    let labels = r"chapters?|ch\.|cap[ií]tulos?|chapitres?|kapitel[ns]?|capitol[oi]|глав[аеуы]|الفصل";
    let more = r"\s*(?:-|–|to|and|a|y|bis|und)\s*(\p{Nd}{1,4})";
    Regex::new(&format!(r"(?i)\b(?:{labels})\s+(\p{{Nd}}{{1,4}}|\p{{L}}+)(?:{more})?")).ok()
});
static NUMBERED: LazyLock<Option<Regex>> = LazyLock::new(|| {
    let number = r"[\p{Nd}〇零一二三四五六七八九十百千廿卅两兩]{1,8}";
    let labels = "บทที่|ตอนที่|ບົດທີ|ជំពូកទី|ជំពូក|အခန်း";
    let all = format!(r"第\s*({number})\s*[章回话話]|({number})\s*章|(?:{labels})\s*(\p{{Nd}}{{1,4}})");
    Regex::new(&all).ok()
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

fn digit(c: char) -> Option<i32> {
    let of = |zero: char| u32::from(c).checked_sub(u32::from(zero)).filter(|n| *n < 10);
    let written = ZEROS.iter().find_map(|zero| of(*zero)).or_else(|| c.to_digit(10));
    let found = written.map(i32::try_from).and_then(Result::ok);
    found.or_else(|| match c {
        '零' => Some(0),
        '两' | '兩' => Some(2),
        _ => HAN_DIGITS.chars().zip(0..).find(|(one, _)| *one == c).map(|(_, n)| n),
    })
}

fn counted(told: &str) -> Option<i32> {
    let (mut total, mut last, mut placed) = (0_i32, None, false);
    for c in told.chars() {
        let place = match c {
            '十' => 10,
            '百' => 100,
            '千' => 1_000,
            '廿' | '卅' => {
                total += if c == '廿' { 20 } else { 30 };
                placed = true;
                continue;
            }
            _ => {
                let next = digit(c)?;
                last = Some(if placed { next } else { last.unwrap_or(0) * 10 + next });
                continue;
            }
        };
        total += last.take().unwrap_or(1) * place;
        placed = true;
    }
    (!told.is_empty()).then(|| total + last.unwrap_or(0))
}

pub(in crate::rules) fn numeral(told: &str) -> Option<i32> {
    let told = told.to_lowercase();
    let named = || NUMBERS.iter().find(|(_, names)| names.contains(&told.as_str()));
    counted(&told).or_else(|| named().map(|(number, _)| *number))
}

fn without(text: &str, pattern: &LazyLock<Option<Regex>>, times: bool, found: &mut Vec<i32>) -> String {
    let Some(pattern) = pattern.as_ref() else {
        return text.to_owned();
    };
    let rest = pattern.replace_all(text, |told: &Captures<'_>| {
        let whole = told.get(0).map_or("", |whole| whole.as_str());
        let before = found.len();
        if !(times && whole.ends_with('回')) {
            let numbers = told.iter().skip(1).flatten();
            found.extend(numbers.filter_map(|one| numeral(one.as_str())));
        }
        if found.len() > before { "0" } else { whole }.to_owned()
    });
    rest.into_owned()
}

pub(in crate::rules) fn chapters(text: &str) -> (Vec<i32>, String) {
    let mut found = Vec::new();
    let japanese = text.chars().any(super::kana);
    let rest = without(text, &LABELLED, false, &mut found);
    let rest = without(&rest, &NUMBERED, japanese, &mut found);
    (found, rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chapter_is_found_in_the_languages_own_numerals() {
        for (text, numbers) in [
            ("chapters 2-9", vec![2, 9]),
            ("Kapitel zwölf", vec![12]),
            ("الفصل ٩", vec![9]),
            ("第十二章", vec![12]),
            ("第一百零三回", vec![103]),
            ("第廿三回", vec![23]),
            ("第二〇章", vec![20]),
            ("第１２章で", vec![12]),
            ("二十三章まで", vec![23]),
            ("第三話", vec![3]),
            ("บทที่ ๑๒", vec![12]),
            ("これが第三回だ", vec![]),
            ("文章", vec![]),
            ("chapter where", vec![]),
        ] {
            assert_eq!(chapters(text).0, numbers, "{text}");
        }
    }
}
