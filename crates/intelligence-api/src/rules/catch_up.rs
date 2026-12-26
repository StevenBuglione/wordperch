use super::brief::{Near, joined, named, people, place, within};
use super::scope::{Passage, Scope};
use super::text::{is_space, string};

const TEXT: usize = 5_000;
const PAGE: usize = 1_500;
const MOST_CHAPTERS: usize = 4;
const START: usize = 400;
const END: usize = 900;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Since {
    pub from: Option<i32>,
    pub past: bool,
}

fn started(passages: &[Passage]) -> String {
    let units: Vec<u16> = passages
        .iter()
        .flat_map(|passage| passage.text.iter().copied().chain([0x0A]))
        .take(START)
        .collect();
    let word = units.iter().rposition(|&unit| is_space(unit)).unwrap_or(units.len());
    string(units.get(..word).unwrap_or_default())
}

fn chapter(scope: &Scope, passages: &[Passage], number: i32) -> Option<String> {
    let own: Vec<Passage> = passages.iter().filter(|one| one.chapter == number).cloned().collect();
    let length: usize = own.iter().map(|one| one.text.len() + 2).sum();
    let heading = named(scope, number);
    if own.is_empty() {
        None
    } else if length <= START + END {
        Some(format!("### {heading}\n\n{}", joined(&own, length)))
    } else {
        Some(format!(
            "### {heading}\n\n{}\n[…]\n{}",
            started(&own),
            joined(&own, END)
        ))
    }
}

pub fn catch_up(scope: &Scope, Near { at, chapters }: Near, since: Since, title: &str) -> Option<String> {
    let up_to = scope.up_to?;
    let so_far = scope.passages.get(..=at)?;
    let here = so_far.last()?.chapter;
    let near = so_far.len() - within(so_far, PAGE)..so_far.len();
    let mut parts = vec![format!("{title}\n{}", place(scope, here, up_to, chapters))];
    if since.past {
        parts.push(format!(
            "They have a later page open, but some pages before it weren't read. Only the words below are known to be \
             read, as far as {}. Say that you can catch them up that far, and never guess at the pages between.",
            named(scope, here)
        ));
    }
    let since = |number: &i32| since.from.is_some_and(|from| number.abs() >= from);
    let mut finished: Vec<i32> = so_far.iter().map(|passage| passage.chapter).filter(since).collect();
    finished.dedup();
    finished.retain(|&number| number != here);
    let old = finished.len().saturating_sub(MOST_CHAPTERS);
    let last: Vec<String> = finished
        .into_iter()
        .skip(old)
        .filter_map(|number| chapter(scope, so_far, number))
        .collect();
    if !last.is_empty() {
        parts.push(format!(
            "## The chapters they finished last time\n\nOnly the start and the end of a long one. […] stands for pages \
             they read that aren't here: don't guess at them.\n\n{}",
            last.join("\n\n")
        ));
    }
    let kept = so_far.len() - within(so_far, TEXT);
    let text = joined(so_far.get(kept..).unwrap_or_default(), TEXT);
    parts.push(format!("## The words up to where they are\n\n{text}"));
    parts.extend(people(scope, near, TEXT).map(|listed| format!("## The people and places so far\n\n{listed}")));
    Some(parts.join("\n\n"))
}

#[cfg(test)]
#[path = "catch_up/tests.rs"]
mod tests;
