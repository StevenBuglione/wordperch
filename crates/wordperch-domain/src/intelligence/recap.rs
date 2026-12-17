//! What a personal recap can cover (Kotlin `assistant/RecapScope.kt`): the chapter the reader is in, what they read
//! in their latest sitting, and the people named so far. Nothing here looks past their place.

use std::collections::HashMap;

use serde::Serialize;

use super::names::NameIndex;
use super::scope::Scope;
use super::text::{ascii_ci_at, cp_at, dollar, is_letter, is_number, is_space, skip_spaces, string, trim};
use super::xray::tally;
use crate::kotlin;

/// A pause longer than this between two completed chapters starts a new sitting.
pub const SITTING_GAP_SECONDS: i64 = 6 * 60 * 60;

/// `RecapBoundary`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecapBoundary {
    pub from: i32,
    pub to: i32,
    pub title: Option<String>,
}

/// `RecapScopes`, as Ktor writes it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecapScopes {
    pub up_to: Option<i32>,
    pub current: Option<RecapBoundary>,
    pub since: Option<RecapBoundary>,
    pub people: Vec<String>,
}

/// `latestSitting`: the lowest chapter of the latest run of completions within [`SITTING_GAP_SECONDS`] of each
/// other, or `None` with none timed.
pub fn latest_sitting(completions: &[(i32, i64)], up_to: i32) -> Option<i32> {
    let mut timed: Vec<(i32, i64)> = completions
        .iter()
        .copied()
        .filter(|&(chapter, at)| at > 0 && (1..=up_to).contains(&chapter))
        .collect();
    timed.sort_by_key(|&(_, at)| at);
    let mut first = timed.len().checked_sub(1)?;
    while first > 0 && timed[first].1 - timed[first - 1].1 <= SITTING_GAP_SECONDS {
        first -= 1;
    }
    timed[first..].iter().map(|&(chapter, _)| chapter).min()
}

/// `[\s.:—–-]`.
fn separator(unit: u16) -> bool {
    is_space(unit) || matches!(unit, 0x2E | 0x3A | 0x2014 | 0x2013 | 0x2D)
}

/// How much of `text` the title pattern takes from its start:
/// `^(?:(?i:chapter)\s+[\p{L}\p{N}]+|(?:\p{N}+|[IVXLCDM]+)(?=$|\s*[.:—–-]))[\s.:—–-]*`.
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
    while end < text.len() && separator(text[end]) {
        end += 1;
    }
    end
}

/// `chapterTitle`: a chapter's own name from its opening line ("Chapter 12: The Crossing"), `None` when it opens with
/// prose.
pub fn chapter_title(scope: &Scope, chapter: i32) -> Option<String> {
    let opening = trim(&scope.passages.iter().find(|p| p.chapter == chapter)?.text);
    let full_stop = opening.last() == Some(&0x2E) && !opening.ends_with(&[0x2E, 0x2E]);
    if opening.len() > 80 || full_stop {
        return None;
    }
    let name = trim(&opening[numbering(opening)..]);
    (!name.is_empty() && name.len() <= 60).then(|| string(name))
}

/// `recapScopes`, with the reader's completed chapters (`href`, when).
pub fn recap_scopes(scope: &Scope, completions: &[(String, i64)]) -> RecapScopes {
    let Some(up_to) = scope.up_to else {
        return RecapScopes::default();
    };
    let chapter_of: HashMap<&str, i32> = scope.passages.iter().map(|p| (p.href.as_str(), p.chapter)).collect();
    let timed: Vec<(i32, i64)> = completions
        .iter()
        .filter_map(|(href, at)| chapter_of.get(href.as_str()).map(|&c| (c, *at)))
        .collect();
    let sitting = latest_sitting(&timed, up_to);
    let index = NameIndex::new(&scope.passages);
    let mut people = tally(
        index
            .hits
            .iter()
            .filter(|h| index.kind(&h.name) != "place")
            .map(|h| h.name.as_str()),
    );
    people.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| kotlin::compare(a.0, b.0)));
    let title = chapter_title(scope, up_to);
    RecapScopes {
        up_to: Some(up_to),
        current: Some(RecapBoundary {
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
