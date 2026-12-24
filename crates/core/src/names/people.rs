use super::{fold, particle, suffix, without_roles};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct People {
    pub names: Vec<String>,
    pub sure: bool,
}

fn joined(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    for listed in text.split(';') {
        let (mut from, mut at) = (0, 0);
        for word in listed.split_inclusive(char::is_whitespace) {
            let bare = word.trim();
            if from < at && matches!(bare, "&" | "/" | "+") || from < at && bare.eq_ignore_ascii_case("and") {
                found.extend(listed.get(from..at));
                from = at + word.len();
            }
            at += word.len();
        }
        found.extend(listed.get(from..));
    }
    found
}

fn words(text: &str) -> usize {
    text.split_whitespace().count()
}

fn between_commas(text: &str, listed: bool) -> (Vec<&str>, bool) {
    let pieces: Vec<&str> = text
        .split(',')
        .map(str::trim)
        .filter(|piece| !piece.is_empty())
        .collect();
    let one = || (vec![text.trim().trim_end_matches(',')], true);
    let named = pieces.iter().filter(|piece| suffix(piece).is_none()).count();
    let started_by_a_particle = text.split_whitespace().next().is_some_and(particle);
    if named < 2 || (named == 2 && (started_by_a_particle || pieces.iter().any(|piece| words(piece) == 1))) {
        return one();
    }
    if (listed || named > 2) && named == pieces.len() && pieces.iter().all(|piece| words(piece) > 1) {
        return (pieces, true);
    }
    (one().0, false)
}

pub fn people(texts: &[&str]) -> People {
    let mut found = People {
        names: Vec::new(),
        sure: true,
    };
    let mut seen = Vec::new();
    for text in texts {
        let text = without_roles(text);
        let several = joined(&text);
        let shared_surname = several.len() > 1
            && several.windows(2).any(|pair| {
                matches!(pair, [before, after] if words(before) == 1 && words(after) > 1 && !after.contains(','))
            });
        if shared_surname && !text.contains(';') {
            found.sure = false;
            add(&mut found.names, &mut seen, &text);
            continue;
        }
        let last = several.len() - 1;
        let ends_plainly = last > 0 && several.last().is_some_and(|piece| !piece.contains(','));
        for (at, piece) in several.into_iter().enumerate() {
            let (names, sure) = between_commas(piece, ends_plainly && at < last);
            found.sure &= sure;
            for name in names {
                add(&mut found.names, &mut seen, name);
            }
        }
    }
    found
}

fn add(names: &mut Vec<String>, seen: &mut Vec<String>, name: &str) {
    let name = name.trim();
    let key = fold(name);
    if !name.is_empty() && !seen.contains(&key) {
        seen.push(key);
        names.push(name.to_owned());
    }
}
