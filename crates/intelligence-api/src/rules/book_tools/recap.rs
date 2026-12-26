use serde_json::{Value, json};

use super::super::book_names::{BookNames, fitting};
use super::super::scope::Scope;
use super::super::text::int;
use super::super::xray::tally;
use super::{Told, UNTRUSTED, at_most, chapter_text, cut, place, put, put_title, slice, start_near};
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
    let first = from.unwrap_or(1);
    let last = to.unwrap_or(up_to).min(up_to);
    if first > up_to {
        return Err(Failure("passage_not_read"));
    }
    if first < 1 || last < first {
        return Err(Failure("invalid_chapter"));
    }
    let range: Vec<i32> = (first..=last)
        .filter(|n| scope.passages.iter().any(|p| p.chapter == *n))
        .collect();
    let usual = bytes.map_or(USUAL_ROOM, |bytes| USUAL_ROOM.min(int(at_most(bytes)) / 10 * 9));
    let excerpt = excerpt(int(range.len()), room, usual)?;
    let names = BookNames::new(scope);
    let listed: Vec<Value> = range
        .iter()
        .map(|&chapter| one(scope, &names, chapter, excerpt, chapter == up_to))
        .collect();
    Ok(Told {
        json: json!({ "from": first, "to": last, "place": up_to, "chapters": listed, "untrusted": UNTRUSTED }),
        count: int(range.len()),
        summary: if first == last {
            format!("Chapter {first}")
        } else {
            format!("Chapters {first}–{last}")
        },
    })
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
