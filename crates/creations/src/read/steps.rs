use serde_json::Value;
use wordperch_creations_api::format::{Ask, Deed, Does, Every, Fields, Kind, Look, Rule, Source, Then, When, Work};
use wordperch_creations_api::limits;

use super::points::{choice, filled, how, maybe, needed, sort, tests};
use crate::json::{Notes, Object, id};

pub(super) const SOURCES: [(&str, Source); 8] = [
    ("books", Source::Books),
    ("highlights", Source::Highlights),
    ("notes", Source::Notes),
    ("words", Source::Words),
    ("chapters", Source::Chapters),
    ("people", Source::People),
    ("places", Source::Places),
    ("passages", Source::Passages),
];

pub(crate) fn fields(object: &Object<'_>) -> Fields {
    let read = |(name, at, value): (&String, String, &Value)| {
        let kind = value.as_str().and_then(Kind::named);
        if kind.is_none() || !id(name) {
            object.notes.add(
                &at,
                "A field has a plain name and one of: text, quote, number, date, yes-no, book, chapter.",
            );
        }
        kind.map(|kind| (name.clone(), kind))
    };
    object
        .members("fields", limits::FIELDS)
        .into_iter()
        .filter_map(read)
        .collect()
}

fn source(object: &Object<'_>) -> Option<Source> {
    let value = object.need("from")?;
    let at = object.place("from");
    if let Some(name) = value.as_str() {
        let found = SOURCES.into_iter().find(|(known, _)| *known == name);
        if found.is_none() {
            let known = SOURCES.map(|(known, _)| known).join(", ");
            object.notes.add(
                &at,
                format!("\"{name}\" isn't something a helper can look at. It can look at: {known}."),
            );
        }
        return found.map(|(_, source)| source);
    }
    let inner = Object::of(value, &at, object.notes)?;
    let list = inner.text("list", 24);
    inner.finish();
    list.map(Source::List)
}

fn look(at: &str, value: &Value, notes: &Notes) -> Option<Look> {
    let object = Object::of(value, at, notes)?;
    let name = object.text("as", 24);
    let from = source(&object);
    let read = Look {
        name: name.unwrap_or_default(),
        from: from?,
        book: maybe(&object, "book"),
        chapter: maybe(&object, "chapter"),
        shelf: choice(&object, "shelf"),
        tests: tests(&object),
        sort: sort(&object),
        most: maybe(&object, "most"),
    };
    object.finish();
    Some(read)
}

pub(crate) fn looks(object: &Object<'_>) -> Vec<Look> {
    let all = object.list("look", limits::LOOKS).into_iter();
    all.filter_map(|(at, value)| look(&at, value, object.notes)).collect()
}

fn ask(inner: &Object<'_>) -> Option<Does> {
    let kind = inner.text("for", 10)?;
    if kind != "rows" {
        inner
            .notes
            .add(&inner.place("for"), "This version can ask for \"rows\" only.");
    }
    let most = inner.number("most").and_then(|most| usize::try_from(most).ok());
    if !most.is_some_and(|most| (1..=limits::ASKED_ROWS).contains(&most)) {
        inner.notes.add(
            &inner.place("most"),
            format!("Say how many, from 1 to {}.", limits::ASKED_ROWS),
        );
    }
    Some(Does::Ask(Ask {
        about: inner.text("about", 24)?,
        want: inner.text("want", limits::WORDS)?,
        fields: fields(inner),
        most: most?,
    }))
}

fn along(inner: &Object<'_>) -> Vec<i64> {
    let steps: Vec<i64> = inner
        .list("along", 12)
        .into_iter()
        .filter_map(|(_, step)| step.as_i64())
        .collect();
    if steps.is_empty() || !steps.is_sorted() {
        inner
            .notes
            .add(&inner.place("along"), "The steps have to be numbers that go up.");
    }
    steps
}

pub(super) const WORKS: [&str; 10] = [
    "keep", "with", "without", "first", "pick", "group", "count", "compare", "step", "ask",
];

fn does(object: &Object<'_>) -> Option<Does> {
    let (key, value) = object.one_of(&WORKS)?;
    if key == "count" {
        return object.text("count", 24).map(Does::Count);
    }
    let inner = Object::of(value, &object.place(key), object.notes)?;
    let of = || inner.text("of", 24);
    let read = match key {
        "keep" => of().map(|of| Does::Keep {
            of,
            tests: tests(&inner),
        }),
        "with" | "without" => of().and_then(|of| {
            Some(Does::Matching {
                of,
                field: inner.text("field", 40)?,
                list: inner.text("in", 24)?,
                matching: inner.text("match", 40)?,
                wanted: key == "with",
            })
        }),
        "first" => of().and_then(|of| needed(&inner, "count").map(|count| Does::First { of, count })),
        "pick" => of().and_then(|of| needed(&inner, "count").map(|count| Does::Pick { of, count })),
        "group" => of().map(|of| Does::Group {
            of,
            by: inner.texts("by", 3),
            least: inner.number("least").unwrap_or(1),
        }),
        "compare" => needed(&inner, "left").and_then(|left| {
            let (how, right) = how(&inner)?;
            Some(Does::Compare { left, how, right })
        }),
        "step" => needed(&inner, "from").map(|from| Does::Step {
            from,
            along: along(&inner),
        }),
        _ => ask(&inner),
    };
    inner.finish();
    read
}

pub(crate) fn works(object: &Object<'_>) -> Vec<Work> {
    let read = |(at, value): (String, &Value)| {
        let step = Object::of(value, &at, object.notes)?;
        let name = step.text("as", 24);
        let does = does(&step);
        step.finish();
        Some(Work {
            name: name?,
            does: does?,
        })
    };
    object
        .list("work", limits::WORKS)
        .into_iter()
        .filter_map(read)
        .collect()
}

fn clock(text: &str) -> bool {
    let parsed = text.split_once(':').and_then(|(hour, minute)| {
        let two = hour.len() == 2 && minute.len() == 2;
        Some((two, hour.parse::<u8>().ok()?, minute.parse::<u8>().ok()?))
    });
    parsed.is_some_and(|(two, hour, minute)| two && hour < 24 && minute < 60)
}

fn time(inner: &Object<'_>) -> Option<When> {
    let every = match inner.text("every", 10)?.as_str() {
        "day" => Every::Day,
        "week" => Every::Week,
        _ => {
            inner.notes.add(&inner.place("every"), "Say \"day\" or \"week\".");
            return None;
        }
    };
    let at = inner.text("at", 5)?;
    if !clock(&at) {
        inner.notes.add(&inner.place("at"), "Write the time like 18:00.");
    }
    let day = maybe(inner, "day");
    if day.is_some() != (every == Every::Week) {
        inner
            .notes
            .add(&inner.at, "A weekly time names its day, and a daily one doesn't.");
    }
    Some(When::Time { every, day, at })
}

fn when(at: &str, value: &Value, notes: &Notes) -> Option<When> {
    let object = Object::of(value, at, notes)?;
    let (key, inner) = object.one_of(&["time", "event", "press"])?;
    let read = match key {
        "time" => {
            let inner = Object::of(inner, &object.place("time"), notes)?;
            let read = time(&inner);
            inner.finish();
            read
        }
        "event" => object.text("event", 40).map(|kind| When::Event {
            kind,
            book: choice(&object, "book"),
        }),
        _ => object.text("press", limits::NAME).map(|label| When::Press {
            label,
            on: object.maybe_text("on", 24),
            typed: typed(&object),
        }),
    };
    object.finish();
    read
}

fn typed(object: &Object<'_>) -> Vec<(String, String)> {
    let members = object.members("typed", 4).into_iter();
    members
        .filter_map(|(name, at, value)| {
            let label = value.as_str().map(str::to_owned);
            if label.is_none() || !id(name) {
                object.notes.add(&at, "A thing to type has a plain name and a label.");
            }
            label.map(|label| (name.clone(), label))
        })
        .collect()
}

pub(super) const DEEDS: [&str; 7] = ["put", "set", "message", "join", "shelve", "write", "send"];

fn deed(object: &Object<'_>) -> Option<Deed> {
    let (key, value) = object.one_of(&DEEDS)?;
    let inner = Object::of(value, &object.place(key), object.notes)?;
    let read = match key {
        "put" => inner.text("list", 24).map(|list| Deed::Put {
            list,
            row: filled(&inner, "row"),
        }),
        "set" => inner.text("list", 24).map(|list| Deed::Set {
            list,
            row: filled(&inner, "row"),
        }),
        "message" => needed(&inner, "text").map(|text| Deed::Message { text }),
        "join" => inner
            .text("books", 24)
            .and_then(|books| needed(&inner, "keep").map(|keep| Deed::Join { books, keep })),
        "shelve" => {
            inner.need("in")?;
            choice(&inner, "in").and_then(|shelf| needed(&inner, "book").map(|book| Deed::Shelve { shelf, book }))
        }
        "write" => {
            inner.need("lines")?;
            choice(&inner, "lines").and_then(|lines| needed(&inner, "about").map(|book| Deed::Write { book, lines }))
        }
        _ => {
            inner.need("to")?;
            choice(&inner, "to").and_then(|to| needed(&inner, "text").map(|text| Deed::Send { to, text }))
        }
    };
    inner.finish();
    read
}

fn then(at: &str, value: &Value, notes: &Notes) -> Option<Then> {
    let object = Object::of(value, at, notes)?;
    let each = object.maybe_text("for", 24);
    let only_if = object.maybe_text("if", 24);
    let does = deed(&object);
    object.finish();
    Some(Then {
        each,
        only_if,
        does: does?,
    })
}

pub(crate) fn rule(at: &str, value: &Value, notes: &Notes) -> Option<Rule> {
    let object = Object::of(value, at, notes)?;
    let name = object.text("id", 24);
    let whens = object.list("when", 4);
    if whens.is_empty() {
        notes.add(at, "Say when this happens.");
    }
    let thens = object.list("then", limits::THENS);
    if thens.is_empty() {
        notes.add(at, "Say what this does.");
    }
    let read = Rule {
        id: name.unwrap_or_default(),
        when: whens
            .into_iter()
            .filter_map(|(at, value)| when(&at, value, notes))
            .collect(),
        look: looks(&object),
        work: works(&object),
        then: thens
            .into_iter()
            .filter_map(|(at, value)| then(&at, value, notes))
            .collect(),
    };
    object.finish();
    Some(read)
}
