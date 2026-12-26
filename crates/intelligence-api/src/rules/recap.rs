use std::collections::HashMap;

use serde::Serialize;

use super::names::NameIndex;
use super::scope::Scope;
use super::text::{ascii_ci_at, cp_at, dollar, is_letter, is_number, is_space, skip_spaces, string, trim};
use super::xray::tally;
use wordperch_core::utf16;

pub const SITTING_GAP_SECONDS: i64 = 6 * 60 * 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecapBoundary {
    pub from: i32,
    pub to: i32,
    pub title: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecapScopes {
    pub up_to: Option<i32>,
    pub current: Option<RecapBoundary>,
    pub since: Option<RecapBoundary>,
    pub people: Vec<String>,
}

pub fn latest_sitting(completions: &[(i32, i64)], up_to: i32) -> Option<i32> {
    let mut timed: Vec<(i32, i64)> = completions
        .iter()
        .copied()
        .filter(|&(chapter, at)| at > 0 && (1..=up_to).contains(&chapter))
        .collect();
    timed.sort_by_key(|&(_, at)| at);
    let first = timed
        .windows(2)
        .rposition(|pair| matches!(pair, [before, after] if after.1 - before.1 > SITTING_GAP_SECONDS))
        .map_or(0, |gap| gap + 1);
    timed.iter().skip(first).map(|&(chapter, _)| chapter).min()
}

fn separator(unit: u16) -> bool {
    is_space(unit) || matches!(unit, 0x2E | 0x3A | 0x2014 | 0x2013 | 0x2D)
}

fn numbering(text: &[u16]) -> usize {
    let run = |from: usize, keep: &dyn Fn(u32) -> bool| {
        let mut i = from;
        while i < text.len() {
            let (cp, width) = cp_at(text, i);
            if !keep(cp) {
                break;
            }
            i += width;
        }
        i
    };
    let named = || {
        if !ascii_ci_at(text, 0, "chapter") {
            return None;
        }
        let spaced = skip_spaces(text, 7);
        let end = run(spaced, &|cp| is_letter(cp) || is_number(cp));
        (spaced > 7 && end > spaced).then_some(end)
    };
    let numbered = || {
        let first = *text.first()?;
        let end = if is_number(cp_at(text, 0).0) {
            run(0, &is_number)
        } else if b"IVXLCDM".contains(&u8::try_from(first).ok()?) {
            run(0, &|cp| b"IVXLCDM".iter().any(|&r| u32::from(r) == cp))
        } else {
            return None;
        };
        let after = skip_spaces(text, end);
        let stops = dollar(text, end) || text.get(after).is_some_and(|&u| separator(u) && !is_space(u));
        stops.then_some(end)
    };
    let Some(mut end) = named().or_else(numbered) else {
        return 0;
    };
    while text.get(end).is_some_and(|&unit| separator(unit)) {
        end += 1;
    }
    end
}

pub fn chapter_title(scope: &Scope, chapter: i32) -> Option<String> {
    let opening = trim(&scope.passages.iter().find(|p| p.chapter == chapter)?.text);
    let full_stop = opening.last() == Some(&0x2E) && !opening.ends_with(&[0x2E, 0x2E]);
    if opening.len() > 80 || full_stop {
        return None;
    }
    let name = trim(opening.get(numbering(opening)..).unwrap_or_default());
    (!name.is_empty() && name.len() <= 60).then(|| string(name))
}

pub fn timed(scope: &Scope, completions: &[(String, i64)]) -> Vec<(i32, i64)> {
    let mut chapter_of: HashMap<&str, i32> = HashMap::new();
    for passage in scope.passages.iter().filter(|passage| passage.chapter != 0) {
        chapter_of.entry(&passage.href).or_insert(passage.chapter.abs());
    }
    completions
        .iter()
        .filter_map(|(href, at)| chapter_of.get(href.as_str()).map(|&c| (c, *at)))
        .collect()
}

pub fn recap_scopes(scope: &Scope, completions: &[(String, i64)]) -> RecapScopes {
    let Some(up_to) = scope.up_to else {
        return RecapScopes::default();
    };
    let sitting = latest_sitting(&timed(scope, completions), up_to);
    let index = NameIndex::new(&scope.passages);
    let mut people = tally(
        index
            .hits
            .iter()
            .filter(|h| index.kind(&h.name) != "place")
            .map(|h| h.name.as_str()),
    );
    people.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| utf16::compare(a.0, b.0)));
    let title = chapter_title(scope, up_to);
    RecapScopes {
        up_to: Some(up_to),
        current: (up_to > 0).then(|| RecapBoundary {
            from: up_to,
            to: up_to,
            title: title.clone(),
        }),
        since: sitting.map(|from| RecapBoundary { from, to: up_to, title }),
        people: people
            .into_iter()
            .filter(|&(_, n)| n >= 2)
            .take(8)
            .map(|(name, _)| name.to_owned())
            .collect(),
    }
}
