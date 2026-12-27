mod parts;
mod scope;
pub(crate) mod sources;

use std::collections::{BTreeMap, BTreeSet};

use wordperch_creations_api::format::{
    ChoiceKind, Creation, Deed, Does, Fields, Filled, Kind, Look, Piece, Point, Rule, Source, Then, When, Work,
};
use wordperch_creations_api::limits;

use crate::json::{Notes, id};
use scope::{Scope, Shape};

fn chosen_is(scope: &Scope<'_>, id: &str, kinds: &[ChoiceKind], at: &str) {
    match scope.creation.choice(id) {
        Some(choice) if kinds.contains(&choice.kind) => {}
        Some(choice) => scope
            .notes
            .add(at, format!("\"{}\" is the wrong kind of choice here.", choice.label)),
        None => scope.notes.add(at, format!("There is no choice called \"{id}\".")),
    }
}

fn named(scope: &mut Scope<'_>, name: &str, shape: Shape, at: &str) {
    if !id(name) || matches!(name, "row" | "event" | "typed") {
        scope
            .notes
            .add(at, format!("\"{name}\" can't be a name. Use small letters and dashes."));
    }
    if scope.values.insert(name.to_owned(), shape).is_some() {
        scope.notes.add(at, format!("\"{name}\" is used twice."));
    }
}

fn look(scope: &Scope<'_>, look: &Look, at: &str) -> Option<Shape> {
    let (fields, origin) = match &look.from {
        Source::List(id) => {
            let Some(list) = scope.creation.list(id) else {
                scope.notes.add(at, format!("There is no list called \"{id}\"."));
                return None;
            };
            (list.fields.clone(), Some(id.clone()))
        }
        Source::Books => (sources::fields(&look.from)?, Some("books".to_owned())),
        Source::Highlights
        | Source::Notes
        | Source::Words
        | Source::Chapters
        | Source::People
        | Source::Places
        | Source::Passages => (sources::fields(&look.from)?, None),
    };
    let one_book = matches!(
        look.from,
        Source::Chapters | Source::People | Source::Places | Source::Passages
    );
    if one_book && look.book.is_none() {
        scope.notes.add(at, "Say which book.");
    }
    if let Some(book) = &look.book {
        scope.expect(book, Kind::Book, at);
    }
    if let Some(chapter) = &look.chapter {
        scope.expect(chapter, Kind::Chapter, at);
    }
    if let Some(shelf) = &look.shelf {
        chosen_is(
            scope,
            shelf,
            &[ChoiceKind::Shelf, ChoiceKind::Collection, ChoiceKind::OwnCollection],
            at,
        );
    }
    scope.tests(&fields, &look.tests, at);
    if let Some(sort) = &look.sort {
        scope.field(&fields, &sort.by, at);
    }
    if let Some(most) = &look.most {
        scope.expect(most, Kind::Number, at);
    }
    Some(Shape::Rows { fields, origin })
}

fn rows(scope: &Scope<'_>, name: &str, at: &str) -> Option<(Fields, Option<String>)> {
    match scope.rows(name, at)? {
        Shape::Rows { fields, origin } => Some((fields, origin)),
        Shape::Groups { .. } | Shape::Number | Shape::YesNo => {
            scope
                .notes
                .add(at, format!("\"{name}\" is in groups. Use it before grouping."));
            None
        }
    }
}

fn work(scope: &Scope<'_>, work: &Work, at: &str, may_ask: bool) -> Option<Shape> {
    let (of, extra) = match &work.does {
        Does::Keep { of, tests } => {
            let (fields, origin) = rows(scope, of, at)?;
            scope.tests(&fields, tests, at);
            return Some(Shape::Rows { fields, origin });
        }
        Does::Matching {
            of,
            field,
            list,
            matching,
            ..
        } => {
            let (inner, _) = rows(scope, list, at)?;
            let (fields, origin) = rows(scope, of, at)?;
            let pair = (scope.field(&fields, field, at)?, scope.field(&inner, matching, at)?);
            if pair.0 != pair.1 {
                scope.notes.add(at, "These two can't be compared.");
            }
            return Some(Shape::Rows { fields, origin });
        }
        Does::First { of, count } | Does::Pick { of, count } => (of, count),
        Does::Group { of, by, .. } => {
            let (fields, origin) = rows(scope, of, at)?;
            let keys = by
                .iter()
                .filter_map(|name| Some((name.clone(), scope.field(&fields, name, at)?)));
            return Some(Shape::Groups {
                by: keys.collect(),
                fields,
                origin,
            });
        }
        Does::Count(of) => {
            scope.rows(of, at)?;
            return Some(Shape::Number);
        }
        Does::Compare { left, right, .. } => {
            let kind = scope.kind(left, at)?;
            scope.expect(right, kind, at);
            return Some(Shape::YesNo);
        }
        Does::Step { from, .. } => {
            scope.expect(from, Kind::Number, at);
            return Some(Shape::Number);
        }
        Does::Ask(ask) => {
            if !may_ask {
                scope.notes.add(at, "Your AI can't be asked just by looking at a page.");
            }
            rows(scope, &ask.about, at)?;
            if ask
                .fields
                .iter()
                .any(|(_, kind)| !matches!(kind, Kind::Text | Kind::Quote))
            {
                scope
                    .notes
                    .add(at, "An AI can answer with text or words from the book only.");
            }
            return Some(Shape::Rows {
                fields: ask.fields.clone(),
                origin: None,
            });
        }
    };
    scope.expect(extra, Kind::Number, at);
    let (fields, origin) = rows(scope, of, at)?;
    Some(Shape::Rows { fields, origin })
}

fn steps(scope: &mut Scope<'_>, looks: &[Look], works: &[Work], at: &str, may_ask: bool) {
    for step in looks {
        let place = format!("{at}.look.{}", step.name);
        if let Some(shape) = look(scope, step, &place) {
            named(scope, &step.name, shape, &place);
        }
    }
    let asks = works.iter().filter(|step| matches!(step.does, Does::Ask(_))).count();
    if asks > limits::ASKS {
        scope.notes.add(at, "One rule can ask your AI once.");
    }
    for step in works {
        let place = format!("{at}.work.{}", step.name);
        if let Some(shape) = work(scope, step, &place, may_ask) {
            named(scope, &step.name, shape, &place);
        }
    }
}

fn fill(scope: &Scope<'_>, list: &str, row: &Filled, whole: bool, at: &str) {
    let Some(list) = scope.creation.list(list) else {
        scope.notes.add(at, format!("There is no list called \"{list}\"."));
        return;
    };
    for (name, value) in row {
        if let Some(kind) = scope.field(&list.fields, name, at) {
            scope.expect(value, kind, at);
        }
    }
    let given: BTreeSet<&String> = row.iter().map(|(name, _)| name).collect();
    for (name, _) in list.fields.iter().filter(|(name, _)| whole && !given.contains(name)) {
        scope.notes.add(at, format!("\"{name}\" isn't filled in."));
    }
}

fn write(scope: &Scope<'_>, rule: &Rule, book: &Point, lines: &str, at: &str) {
    let finished = |when: &When| matches!(when, When::Event { kind, .. } if kind == sources::FINISHED);
    if !rule.when.iter().all(finished) || !matches!(book, Point::Event(_)) {
        let says = "Only the book that was just finished can go in the reader's notes.";
        scope.notes.add(at, says);
    }
    chosen_is(scope, lines, &[ChoiceKind::Lines], at);
    scope.expect(book, Kind::Book, at);
}

fn then(scope: &Scope<'_>, rule: &Rule, then: &Then, at: &str) {
    if let Some(name) = &then.only_if
        && !matches!(scope.values.get(name), Some(Shape::YesNo))
    {
        scope.notes.add(at, format!("\"{name}\" isn't a yes or no."));
    }
    let row = then.each.as_ref().and_then(|name| scope.rows(name, at));
    let inner = scope.inside(row);
    match &then.does {
        Deed::Put { list, row } => fill(&inner, list, row, true, at),
        Deed::Set { list, row } => {
            if inner.row.as_ref().and_then(Shape::origin) != Some(list.as_str()) {
                scope
                    .notes
                    .add(at, format!("This can change only things that came from \"{list}\"."));
            }
            fill(&inner, list, row, false, at);
        }
        Deed::Message { text } => inner.text(text, at),
        Deed::Join { books, keep } => {
            let from = scope.rows(books, at);
            if from.as_ref().and_then(Shape::origin) != Some("books") {
                scope.notes.add(at, "Only books can be joined.");
            }
            inner.expect(keep, Kind::Book, at);
        }
        Deed::Shelve { shelf, book } => {
            chosen_is(scope, shelf, &[ChoiceKind::OwnCollection], at);
            inner.expect(book, Kind::Book, at);
        }
        Deed::Write { book, lines } => write(&inner, rule, book, lines, at),
        Deed::Send { to, text } => {
            chosen_is(scope, to, &[ChoiceKind::Connection], at);
            inner.text(text, at);
        }
    }
}

fn both(one: Option<Fields>, other: Fields) -> Fields {
    match one {
        Some(one) => one.into_iter().filter(|field| other.contains(field)).collect(),
        None => other,
    }
}

fn pressed_row(scope: &Scope<'_>, on: &str, at: &str) -> Option<Shape> {
    let fields = if on == "books" {
        sources::fields(&Source::Books)
    } else {
        scope.creation.list(on).map(|list| list.fields.clone())
    };
    if fields.is_none() {
        scope.notes.add(at, format!("\"{on}\" is neither a list nor books."));
    }
    fields.map(|fields| Shape::Rows {
        fields,
        origin: Some(on.to_owned()),
    })
}

fn whens(scope: &mut Scope<'_>, rule: &Rule, at: &str) {
    let alone = rule.when.len() == 1;
    let mut event: Option<Fields> = None;
    for when in &rule.when {
        let given = match when {
            When::Time { day, .. } => {
                if let Some(day) = day {
                    weekday(scope, day, at);
                }
                Vec::new()
            }
            When::Event { kind, book } => {
                if let Some(book) = book {
                    chosen_is(scope, book, &[ChoiceKind::Book], at);
                }
                sources::event_fields(kind).unwrap_or_else(|| {
                    let known = sources::EVENTS.join(", ");
                    scope.notes.add(
                        at,
                        format!("\"{kind}\" isn't something that happens. There is: {known}."),
                    );
                    Vec::new()
                })
            }
            When::Press { on, typed, .. } => {
                if !alone && (on.is_some() || !typed.is_empty()) {
                    scope
                        .notes
                        .add(at, "A button on a thing, or one with typing, needs a rule of its own.");
                }
                scope.row = on.as_ref().and_then(|on| pressed_row(scope, on, at));
                scope.typed = typed.iter().map(|(name, _)| name.clone()).collect();
                Vec::new()
            }
        };
        event = Some(both(event, given));
    }
    scope.event = event;
}

fn weekday(scope: &Scope<'_>, day: &Point, at: &str) {
    match day {
        Point::Choice(id) => chosen_is(scope, id, &[ChoiceKind::Weekday], at),
        Point::Words(pieces) if matches!(pieces.as_slice(), [Piece::Said(day)] if crate::read::DAYS.contains(&day.as_str())) =>
            {}
        Point::Words(_)
        | Point::Number(_)
        | Point::YesNo(_)
        | Point::Event(_)
        | Point::Row(_)
        | Point::Typed(_)
        | Point::Value(_)
        | Point::Today
        | Point::DaysFromToday(_)
        | Point::OpenBook => scope.notes.add(at, "Say a day of the week."),
    }
}

pub(crate) fn check(creation: &Creation, notes: &Notes) {
    let fresh = || Scope {
        creation,
        notes,
        values: BTreeMap::new(),
        event: None,
        typed: Vec::new(),
        row: None,
        open_book: false,
    };
    let mut seen = BTreeSet::new();
    for rule in &creation.rules {
        let at = format!("rules.{}", rule.id);
        if !id(&rule.id) || !seen.insert(&rule.id) {
            notes.add(&at, "Every rule needs a plain name of its own.");
        }
        let mut scope = fresh();
        whens(&mut scope, rule, &at);
        steps(&mut scope, &rule.look, &rule.work, &at, true);
        for (index, one) in rule.then.iter().enumerate() {
            then(&scope, rule, one, &format!("{at}.then.{index}"));
        }
    }
    for show in &creation.shows {
        parts::show(fresh(), show);
    }
}
