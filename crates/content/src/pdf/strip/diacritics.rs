use wordperch_core::numeric::Approx;

use super::position::{Position, completely_contains, contains};

pub(super) fn is_diacritic(text: &str) -> bool {
    use unicode_general_category::GeneralCategory as G;
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.len_utf16() == 1 => matches!(
            unicode_general_category::get_general_category(c),
            G::NonspacingMark | G::ModifierSymbol | G::ModifierLetter
        ),
        _ => false,
    }
}

pub(super) const DIACRITICS: &[(char, char)] = &[
    ('\u{60}', '\u{300}'),
    ('\u{2CB}', '\u{300}'),
    ('\u{27}', '\u{301}'),
    ('\u{2B9}', '\u{301}'),
    ('\u{2CA}', '\u{301}'),
    ('\u{5E}', '\u{302}'),
    ('\u{2C6}', '\u{302}'),
    ('\u{7E}', '\u{303}'),
    ('\u{2C9}', '\u{304}'),
    ('\u{B0}', '\u{30A}'),
    ('\u{2BA}', '\u{30B}'),
    ('\u{2C7}', '\u{30C}'),
    ('\u{2C8}', '\u{30D}'),
    ('\u{22}', '\u{30E}'),
    ('\u{2BB}', '\u{312}'),
    ('\u{2BC}', '\u{313}'),
    ('\u{486}', '\u{313}'),
    ('\u{55A}', '\u{313}'),
    ('\u{2BD}', '\u{314}'),
    ('\u{485}', '\u{314}'),
    ('\u{559}', '\u{314}'),
    ('\u{2D4}', '\u{31D}'),
    ('\u{2D5}', '\u{31E}'),
    ('\u{2D6}', '\u{31F}'),
    ('\u{2D7}', '\u{320}'),
    ('\u{2B2}', '\u{321}'),
    ('\u{2CC}', '\u{329}'),
    ('\u{2B7}', '\u{32B}'),
    ('\u{2CD}', '\u{331}'),
    ('\u{5F}', '\u{332}'),
    ('\u{204E}', '\u{359}'),
];

pub(super) fn combine_diacritic(text: &str) -> String {
    let first = text.chars().next();
    if let Some(&(_, combining)) = DIACRITICS.iter().find(|(spacing, _)| Some(*spacing) == first) {
        return combining.to_string();
    }
    java_trim(&unicode_normalization::UnicodeNormalization::nfkc(text).collect::<String>()).to_owned()
}

pub(super) fn java_trim(text: &str) -> &str {
    text.trim_matches(|c: char| c <= ' ')
}

pub(super) fn merge_diacritic(base: &mut Position, diacritic: &Position) {
    base.text.push_str(&combine_diacritic(&diacritic.text));
    base.widths += 1;
}

pub(super) fn collect(positions: Vec<Position>) -> Vec<Position> {
    let mut seen: std::collections::HashMap<String, Vec<(f32, f32)>> = std::collections::HashMap::new();
    let mut kept: Vec<Position> = Vec::new();
    for position in positions {
        let tolerance = position.width / Approx::<f32>::approx(position.text.encode_utf16().count().max(1)) / 3.0;
        let same = seen.entry(position.text.clone()).or_default();
        let duplicate = same.iter().any(|(x, y)| {
            *x >= position.x - tolerance
                && *x < position.x + tolerance
                && *y >= position.y - tolerance
                && *y < position.y + tolerance
        });
        if duplicate {
            continue;
        }
        same.push((position.x, position.y));
        match kept.last_mut() {
            Some(previous) if is_diacritic(&position.text) && contains(previous, &position) => {
                merge_diacritic(previous, &position);
            }
            Some(previous) if is_diacritic(&previous.text) && contains(&position, previous) => {
                let diacritic = std::mem::replace(previous, position);
                merge_diacritic(previous, &diacritic);
            }
            _ => kept.push(position),
        }
    }
    kept
}

pub(super) fn remove_contained_spaces(order: &mut Vec<usize>, positions: &[Position]) {
    let mut kept = Vec::with_capacity(order.len());
    let mut previous: Option<usize> = None;
    for &at in order.iter() {
        if let Some(prev) = previous
            && let (Some(current), Some(before)) = (positions.get(at), positions.get(prev))
            && current.text == " "
            && completely_contains(before, current)
        {
            continue;
        }
        kept.push(at);
        previous = Some(at);
    }
    *order = kept;
}
