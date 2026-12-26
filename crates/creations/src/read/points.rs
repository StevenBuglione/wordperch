use serde_json::Value;
use wordperch_creations_api::format::{Filled, How, Piece, Point, Sort, Test};
use wordperch_creations_api::limits;

use crate::json::{Notes, Object};

fn slot(name: &str) -> Point {
    match name.split_once('.') {
        Some(("row", field)) => Point::Row(field.to_owned()),
        Some(("event", field)) => Point::Event(field.to_owned()),
        Some(("typed", field)) => Point::Typed(field.to_owned()),
        Some(_) | None => Point::Value(name.to_owned()),
    }
}

fn pieces(text: &str, at: &str, notes: &Notes) -> Vec<Piece> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some((said, after)) = rest.split_once('{') {
        let Some((name, after)) = after.split_once('}') else {
            notes.add(at, "A brace is opened and never closed.");
            return found;
        };
        if !said.is_empty() {
            found.push(Piece::Said(said.to_owned()));
        }
        found.push(Piece::Slot(slot(name)));
        rest = after;
    }
    if !rest.is_empty() || found.is_empty() {
        found.push(Piece::Said(rest.to_owned()));
    }
    found
}

pub(crate) fn point(value: &Value, at: &str, notes: &Notes) -> Option<Point> {
    if let Some(text) = value.as_str() {
        if text.chars().count() > limits::WORDS {
            notes.add(at, format!("This is longer than {} characters.", limits::WORDS));
        }
        return Some(Point::Words(pieces(text, at, notes)));
    }
    if let Some(number) = value.as_i64() {
        return Some(Point::Number(number));
    }
    if let Some(yes) = value.as_bool() {
        return Some(Point::YesNo(yes));
    }
    let object = Object::of(value, at, notes)?;
    let keys = [
        "choice",
        "event",
        "row",
        "typed",
        "value",
        "now",
        "place",
        "days-from-today",
    ];
    let (key, inner) = object.one_of(&keys)?;
    let place = object.place(key);
    object.finish();
    if key == "days-from-today" {
        return point(inner, &place, notes).map(|days| Point::DaysFromToday(Box::new(days)));
    }
    let name = inner.as_str().unwrap_or_default().to_owned();
    match (key, name.as_str()) {
        (_, "") => notes.add(&place, "This has to be a name."),
        ("choice", _) => return Some(Point::Choice(name)),
        ("event", _) => return Some(Point::Event(name)),
        ("row", _) => return Some(Point::Row(name)),
        ("typed", _) => return Some(Point::Typed(name)),
        ("value", _) => return Some(Point::Value(name)),
        ("now", "today") => return Some(Point::Today),
        ("place", "book") => return Some(Point::OpenBook),
        _ => notes.add(&place, format!("\"{name}\" isn't known here.")),
    }
    None
}

pub(crate) fn needed(object: &Object<'_>, key: &str) -> Option<Point> {
    point(object.need(key)?, &object.place(key), object.notes)
}

pub(crate) fn maybe(object: &Object<'_>, key: &str) -> Option<Point> {
    point(object.get(key)?, &object.place(key), object.notes)
}

pub(crate) fn choice(object: &Object<'_>, key: &str) -> Option<String> {
    match maybe(object, key)? {
        Point::Choice(id) => Some(id),
        Point::Words(_)
        | Point::Number(_)
        | Point::YesNo(_)
        | Point::Event(_)
        | Point::Row(_)
        | Point::Typed(_)
        | Point::Value(_)
        | Point::Today
        | Point::DaysFromToday(_)
        | Point::OpenBook => {
            object
                .notes
                .add(&object.place(key), "Only something the reader chose can be used here.");
            None
        }
    }
}

const HOWS: [(&str, How); 4] = [
    ("is", How::Is),
    ("is-not", How::IsNot),
    ("at-least", How::AtLeast),
    ("at-most", How::AtMost),
];

pub(crate) fn how(object: &Object<'_>) -> Option<(How, Point)> {
    let (key, value) = object.one_of(&HOWS.map(|(name, _)| name))?;
    let (_, how) = HOWS.into_iter().find(|(name, _)| *name == key)?;
    point(value, &object.place(key), object.notes).map(|value| (how, value))
}

pub(crate) fn tests(object: &Object<'_>) -> Vec<Test> {
    let read = |(at, value): (String, &Value)| {
        let test = Object::of(value, &at, object.notes)?;
        let field = test.text("field", 40);
        let compared = how(&test);
        test.finish();
        let (how, value) = compared?;
        Some(Test {
            field: field?,
            how,
            value,
        })
    };
    object.list("where", 8).into_iter().filter_map(read).collect()
}

pub(crate) fn sort(object: &Object<'_>) -> Option<Sort> {
    let inner = Object::of(object.get("sort")?, &object.place("sort"), object.notes)?;
    let by = inner.text("by", 40);
    let down = inner.yes("down");
    inner.finish();
    Some(Sort { by: by?, down })
}

pub(crate) fn filled(object: &Object<'_>, key: &str) -> Filled {
    let members = object.members(key, limits::FIELDS).into_iter();
    members
        .filter_map(|(name, at, value)| point(value, &at, object.notes).map(|point| (name.clone(), point)))
        .collect()
}
