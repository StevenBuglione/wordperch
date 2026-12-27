#[cfg(test)]
mod known;
mod points;
mod shows;
mod steps;

use serde_json::Value;
use wordperch_creations_api::format::{Choice, ChoiceKind, Creation, List, Start};
use wordperch_creations_api::{Problem, limits};

use crate::check;
use crate::json::{Notes, Object, id};

const ICONS: [&str; 12] = [
    "moon", "people", "cards", "books", "list", "path", "clock", "star", "bookmark", "chat", "calendar", "leaf",
];

pub(crate) const LINES: [i64; 3] = [0, 1, 3];

const CHOICES: [(&str, ChoiceKind); 9] = [
    ("book", ChoiceKind::Book),
    ("shelf", ChoiceKind::Shelf),
    ("collection", ChoiceKind::Collection),
    ("own-collection", ChoiceKind::OwnCollection),
    ("connection", ChoiceKind::Connection),
    ("minutes", ChoiceKind::Minutes),
    ("number", ChoiceKind::Number),
    ("lines", ChoiceKind::Lines),
    ("weekday", ChoiceKind::Weekday),
];

pub(crate) const DAYS: [&str; 7] = [
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];

fn start(object: &Object<'_>, kind: ChoiceKind) -> Option<Start> {
    let value = object.get("start")?;
    let start = match kind {
        ChoiceKind::Minutes | ChoiceKind::Number => value.as_i64().map(Start::Number),
        ChoiceKind::Lines => value.as_i64().filter(|lines| LINES.contains(lines)).map(Start::Number),
        ChoiceKind::Weekday => value
            .as_str()
            .filter(|day| DAYS.contains(day))
            .map(|day| Start::Word(day.to_owned())),
        ChoiceKind::Book
        | ChoiceKind::Shelf
        | ChoiceKind::Collection
        | ChoiceKind::OwnCollection
        | ChoiceKind::Connection => None,
    };
    if start.is_none() {
        object.notes.add(
            &object.place("start"),
            "This can't be decided for the reader. They choose it themselves.",
        );
    }
    start
}

fn choice(name: &str, at: &str, value: &Value, notes: &Notes) -> Option<Choice> {
    let object = Object::of(value, at, notes)?;
    let label = object.text("label", limits::NAME);
    let said = object.text("kind", 20)?;
    let kind = CHOICES
        .into_iter()
        .find(|(known, _)| *known == said)
        .map(|(_, kind)| kind);
    if kind.is_none() || !id(name) {
        let known = CHOICES.map(|(known, _)| known).join(", ");
        notes.add(
            at,
            format!("A choice has a plain name and one of these kinds: {known}."),
        );
    }
    let kind = kind?;
    let read = Choice {
        id: name.to_owned(),
        label: label?,
        kind,
        optional: object.yes("optional"),
        start: start(&object, kind),
        least: object.number("least"),
        most: object.number("most"),
    };
    object.finish();
    Some(read)
}

fn list(name: &str, at: &str, value: &Value, notes: &Notes) -> Option<List> {
    let object = Object::of(value, at, notes)?;
    let most = object
        .number("most")
        .and_then(|most| usize::try_from(most).ok())
        .unwrap_or(limits::KEPT);
    if most == 0 || most > limits::KEPT {
        notes.add(&object.place("most"), format!("A list holds at most {}.", limits::KEPT));
    }
    let label = object.text("label", limits::NAME);
    let read = List {
        id: name.to_owned(),
        label: label?,
        fields: steps::fields(&object),
        once: object.texts("once", 3),
        most,
    };
    if read.fields.is_empty() || !id(name) {
        notes.add(at, "A list has a plain name and at least one field.");
    }
    for field in read
        .once
        .iter()
        .filter(|field| !read.fields.iter().any(|(name, _)| name == *field))
    {
        notes.add(&object.place("once"), format!("The list has no field \"{field}\"."));
    }
    object.finish();
    Some(read)
}

fn creation(object: &Object<'_>) -> Option<Creation> {
    let notes = object.notes;
    if object.number("format") != Some(1) {
        notes.add("format", "This server reads format 1.");
    }
    let name = object.text("name", limits::NAME);
    let icon = object.text("icon", 20);
    if icon.as_deref().is_some_and(|icon| !ICONS.contains(&icon)) {
        notes.add("icon", format!("Pick one of: {}.", ICONS.join(", ")));
    }
    let choices = object.members("choices", limits::CHOICES).into_iter();
    let lists = object.members("lists", limits::LISTS).into_iter();
    let rules = object.list("rules", limits::RULES).into_iter();
    let shows = object.list("shows", limits::SHOWS).into_iter();
    let read = Creation {
        choices: choices
            .filter_map(|(name, at, value)| choice(name, &at, value, notes))
            .collect(),
        lists: lists
            .filter_map(|(name, at, value)| list(name, &at, value, notes))
            .collect(),
        rules: rules.filter_map(|(at, value)| steps::rule(&at, value, notes)).collect(),
        shows: shows.filter_map(|(at, value)| shows::show(&at, value, notes)).collect(),
        name: name?,
        icon: icon?,
    };
    if read.rules.is_empty() && read.shows.is_empty() {
        notes.add("", "This does nothing yet.");
    }
    Some(read)
}

pub(crate) fn read(text: &str) -> Result<Creation, Vec<Problem>> {
    let notes = Notes::default();
    if text.len() > limits::FILE {
        notes.add("", "This is too long for a helper.");
        return Err(notes.all());
    }
    let value: Value = match serde_json::from_str(text) {
        Ok(value) => value,
        Err(error) => {
            notes.add("", format!("This can't be read: {error}."));
            return Err(notes.all());
        }
    };
    let read = Object::of(&value, "", &notes).and_then(|object| {
        let read = creation(&object);
        object.finish();
        read
    });
    if let Some(creation) = &read {
        check::check(creation, &notes);
    }
    let problems = notes.all();
    match read {
        Some(creation) if problems.is_empty() => Ok(creation),
        _ => Err(problems),
    }
}
