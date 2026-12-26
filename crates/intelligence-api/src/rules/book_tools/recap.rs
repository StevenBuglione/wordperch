use serde_json::{Value, json};

use super::super::book_names::{BookNames, fitting};
use super::super::scope::{Scope, order};
use super::super::text::int;
use super::super::xray::tally;
use super::{
    Told, UNTRUSTED, at_most, chapter_text, cut, many, place, put, put_title, put_unnumbered, slice, start_near,
    unnumbered,
};
use wordperch_core::reading::{Failure, at};

const EXCERPT: i32 = 360;
const LEAST: i32 = 40;
const PEOPLE: usize = 5;
const LETTERS: usize = 54;
const USUAL_ROOM: i32 = 60_000;

pub fn recap(
    scope: &Scope,
    from: Option<i32>,
    to: Option<i32>,
    room: i32,
    bytes: Option<u32>,
) -> Result<Told, Failure> {
    let up_to = place(scope)?;
    if from.is_some_and(|from| from.saturating_abs() > up_to) {
        return Err(Failure("passage_not_read"));
    }
    let first = from.map(order);
    let last = to.map_or((up_to, true), order).min((up_to, true));
    if first.is_some_and(|first| last < first) || from == Some(0) && up_to > 0 && !holds(scope, 0) {
        return Err(Failure("invalid_chapter"));
    }
    let within = |n: &i32| first.is_none_or(|first| first <= order(*n)) && order(*n) <= last && holds(scope, *n);
    let range: Vec<i32> = scope.begun().into_iter().filter(within).collect();
    let (from, to) = (from.unwrap_or(1.min(up_to)), to.unwrap_or(up_to).min(up_to));
    let usual = bytes.map_or(USUAL_ROOM, |bytes| USUAL_ROOM.min(int(at_most(bytes)) / 10 * 9));
    let beside = unnumbered(scope);
    let excerpt = excerpt(int(range.len()), room - beside, usual - beside)?;
    let names = BookNames::new(scope);
    let listed: Vec<Value> = range
        .iter()
        .map(|&chapter| one(scope, &names, chapter, excerpt, Some(chapter) == scope.current()))
        .collect();
    let mut json = json!({ "from": from, "to": to, "place": up_to, "chapters": listed, "untrusted": UNTRUSTED });
    put_unnumbered(&mut json, scope);
    Ok(Told {
        json,
        count: int(range.len()),
        summary: match (scope.says(from), scope.says(to)) {
            (Some(only), Some(_)) if from == to => only,
            (Some(first), Some(_)) => format!("{}–{to}", first.replacen("Chapter", "Chapters", 1)),
            _ => many(int(range.len()), "part", "parts"),
        },
    })
}

fn holds(scope: &Scope, chapter: i32) -> bool {
    scope.passages.iter().any(|passage| passage.chapter == chapter)
}

fn excerpt(chapters: i32, room: i32, usual: i32) -> Result<usize, Failure> {
    let share = |room: i32| (room - 300) / (chapters * 2 + 1) - 80;
    let each = share(room.min(usual)).max(share(room).min(LEAST)).min(EXCERPT);
    if each < LEAST {
        return Err(Failure("turn_budget_used"));
    }
    Ok(at(each))
}

fn one(scope: &Scope, names: &BookNames, chapter: i32, excerpt: usize, current: bool) -> Value {
    let text = chapter_text(scope, chapter);
    let mut people = tally(
        names
            .people()
            .filter(|hit| scope.passages.get(hit.passage).is_some_and(|p| p.chapter == chapter))
            .map(|hit| hit.name.as_str()),
    );
    people.sort_by_key(|&(_, mentions)| std::cmp::Reverse(mentions));
    let people = people.into_iter().map(|(name, _)| name).take(PEOPLE);
    let people: Vec<&str> = fitting(people, LETTERS).collect();
    let mut json = json!({ "chapter": chapter });
    put_title(&mut json, scope, chapter);
    put(&mut json, "opens", slice(&text, 0, cut(&text, 0, excerpt)).into());
    if text.len() > excerpt {
        let tail = start_near(&text, text.len() - excerpt);
        put(&mut json, "leavesOff", slice(&text, tail, text.len()).into());
    }
    put(&mut json, "people", json!(people));
    put(&mut json, "current", current.into());
    json
}
