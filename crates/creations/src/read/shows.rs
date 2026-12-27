use serde_json::Value;
use wordperch_creations_api::format::{Draws, Part, Place, Show};
use wordperch_creations_api::limits;

use super::points::{choice, maybe, needed};
use super::steps::{looks, works};
use crate::json::{Notes, Object};

pub(super) const PLACES: [(&str, Place); 5] = [
    ("home", Place::Home),
    ("page", Place::Page),
    ("book-page", Place::BookPage),
    ("chapter-end", Place::ChapterEnd),
    ("tv-pause", Place::TvPause),
];

pub(super) const DRAWS: [&str; 10] = [
    "book", "person", "quote", "row", "card", "covers", "path", "section", "button", "form",
];

fn buttons(object: &Object<'_>) -> Vec<String> {
    let all = object.list("buttons", 3).into_iter();
    all.filter_map(|(at, value)| {
        let inner = Object::of(value, &at, object.notes)?;
        let press = inner.text("press", 24);
        inner.finish();
        press
    })
    .collect()
}

fn draws(object: &Object<'_>) -> Option<Draws> {
    let (key, value) = object.one_of(&DRAWS)?;
    let inner = Object::of(value, &object.place(key), object.notes)?;
    let read = match key {
        "book" => needed(&inner, "book").map(|book| Draws::Book {
            book,
            note: maybe(&inner, "note"),
            buttons: buttons(&inner),
        }),
        "person" => needed(&inner, "name").and_then(|name| {
            Some(Draws::Person {
                name,
                line: needed(&inner, "line")?,
                aside: maybe(&inner, "aside"),
                words: maybe(&inner, "words"),
            })
        }),
        "quote" => needed(&inner, "text").map(Draws::Quote),
        "row" => {
            needed(&inner, "label").and_then(|label| needed(&inner, "value").map(|value| Draws::Row { label, value }))
        }
        "card" => needed(&inner, "front").and_then(|front| {
            Some(Draws::Card {
                front,
                back: needed(&inner, "back")?,
                quote: maybe(&inner, "quote"),
                buttons: buttons(&inner),
            })
        }),
        "covers" => inner.text("books", 24).map(|books| Draws::Covers {
            books,
            numbered: inner.yes("numbered"),
        }),
        "path" => inner.text("stops", 24).and_then(|stops| {
            Some(Draws::Path {
                stops,
                name: inner.text("name", 40)?,
                line: inner.text("line", 40)?,
            })
        }),
        "section" => needed(&inner, "title").map(|title| Draws::Section {
            title,
            parts: parts(&inner),
        }),
        "button" => inner.text("press", 24).map(Draws::Button),
        _ => inner.text("press", 24).map(Draws::Form),
    };
    inner.finish();
    read
}

fn parts(object: &Object<'_>) -> Vec<Part> {
    let all = object.list("parts", limits::PARTS).into_iter();
    all.filter_map(|(at, value)| {
        let part = Object::of(value, &at, object.notes)?;
        let each = part.maybe_text("each", 24);
        let draws = draws(&part);
        part.finish();
        Some(Part { each, draws: draws? })
    })
    .collect()
}

pub(crate) fn show(at: &str, value: &Value, notes: &Notes) -> Option<Show> {
    let object = Object::of(value, at, notes)?;
    let name = object.text("at", 20)?;
    let place = PLACES
        .into_iter()
        .find(|(known, _)| *known == name)
        .map(|(_, place)| place);
    if place.is_none() {
        let known = PLACES.map(|(known, _)| known).join(", ");
        notes.add(&object.place("at"), format!("A helper can be shown at: {known}."));
    }
    let read = Show {
        at: place?,
        book: choice(&object, "book"),
        look: looks(&object),
        work: works(&object),
        parts: parts(&object),
        empty: object.maybe_text("empty", limits::WORDS),
    };
    if read.parts.is_empty() {
        notes.add(at, "Say what is shown.");
    }
    object.finish();
    Some(read)
}
