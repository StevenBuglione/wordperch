use wordperch_creations_api::format::{
    ChoiceKind, Creation, Deed, Does, Draws, Kind, Part, Place, Rule, Show, Then, When, Work,
};

use super::scope::{Scope, Shape};
use super::{chosen_is, rows, steps};

fn press<'a>(scope: &Scope<'a>, id: &str, at: &str) -> Option<(&'a Rule, bool)> {
    let found = scope.creation.rule(id).and_then(|rule| {
        let press = rule.when.iter().find_map(|when| match when {
            When::Press { on, typed, .. } => Some((on.as_deref(), typed.is_empty())),
            When::Time { .. } | When::Event { .. } => None,
        });
        press.map(|(on, plain)| (rule, on, plain))
    });
    let Some((rule, on, plain)) = found else {
        scope
            .notes
            .add(at, format!("No rule called \"{id}\" waits for a button."));
        return None;
    };
    if on.is_some() && scope.row.as_ref().and_then(Shape::origin) != on {
        scope
            .notes
            .add(at, format!("\"{id}\" needs one of its own things beside it."));
    }
    Some((rule, plain))
}

fn button(scope: &Scope<'_>, id: &str, at: &str) {
    if press(scope, id, at).is_some_and(|(_, plain)| !plain) {
        scope.notes.add(at, format!("\"{id}\" needs typing. Use a form."));
    }
}

fn draws(scope: &Scope<'_>, draws: &Draws, at: &str) {
    match draws {
        Draws::Book { book, note, buttons } => {
            scope.expect(book, Kind::Book, at);
            if let Some(point) = note {
                scope.text(point, at);
            }
            for id in buttons {
                button(scope, id, at);
            }
        }
        Draws::Person {
            name,
            line,
            aside,
            words,
        } => {
            for point in [name, line].into_iter().chain(aside) {
                scope.text(point, at);
            }
            if let Some(words) = words {
                scope.expect(words, Kind::Quote, at);
            }
        }
        Draws::Quote(text) => scope.expect(text, Kind::Quote, at),
        Draws::Row { label, value } => {
            scope.text(label, at);
            scope.text(value, at);
        }
        Draws::Card {
            front,
            back,
            quote,
            buttons,
        } => {
            for point in [front, back].into_iter().chain(quote) {
                scope.text(point, at);
            }
            for id in buttons {
                button(scope, id, at);
            }
        }
        Draws::Covers { books, .. } => {
            if let Some((fields, _)) = rows(scope, books, at) {
                scope.field(&fields, "book", at);
            }
        }
        Draws::Path { stops, name, line } => {
            if let Some((fields, _)) = rows(scope, stops, at) {
                scope.field(&fields, name, at);
                scope.field(&fields, line, at);
            }
        }
        Draws::Section { title, parts } => {
            scope.text(title, at);
            every(scope, parts, at);
        }
        Draws::Button(id) => button(scope, id, at),
        Draws::Form(id) => {
            if press(scope, id, at).is_some_and(|(_, plain)| plain) {
                scope.notes.add(at, format!("\"{id}\" has nothing to type."));
            }
        }
    }
}

fn holds_claims(creation: &Creation, list: &str) -> bool {
    creation.rules.iter().any(|rule| {
        let asks = |work: &Work| matches!(&work.does, Does::Ask(ask) if ask.claims());
        let puts = |then: &Then| matches!(&then.does, Deed::Put { list: into, .. } if into == list);
        rule.work.iter().any(asks) && rule.then.iter().any(puts)
    })
}

fn claims_have_their_words(scope: &Scope<'_>, part: &Part, at: &str) {
    let shows_words = match &part.draws {
        Draws::Person { words, .. } => words.is_some(),
        Draws::Card { quote, .. } => quote.is_some(),
        Draws::Quote(_) => true,
        Draws::Section { .. } | Draws::Button(_) | Draws::Form(_) | Draws::Covers { .. } => return,
        Draws::Book { .. } | Draws::Row { .. } | Draws::Path { .. } => false,
    };
    let source = if let Draws::Path { stops, .. } = &part.draws {
        scope.rows(stops, at)
    } else {
        scope.row.clone()
    };
    let list = source.as_ref().and_then(Shape::origin);
    if !shows_words && list.is_some_and(|list| holds_claims(scope.creation, list)) {
        scope
            .notes
            .add(at, "An AI found this. Show the words it comes from beside it.");
    }
}

fn every(scope: &Scope<'_>, parts: &[Part], at: &str) {
    if at.matches(".parts.").count() > 2 {
        scope.notes.add(at, "Sections can't go deeper than this.");
        return;
    }
    for (index, part) in parts.iter().enumerate() {
        let at = format!("{at}.parts.{index}");
        let row = part.each.as_ref().and_then(|name| scope.rows(name, &at));
        let inner = scope.inside(row);
        claims_have_their_words(&inner, part, &at);
        draws(&inner, &part.draws, &at);
    }
}

pub(super) const fn name(place: Place) -> &'static str {
    match place {
        Place::Home => "home",
        Place::Page => "page",
        Place::BookPage => "book-page",
        Place::ChapterEnd => "chapter-end",
        Place::TvPause => "tv-pause",
    }
}

pub(super) fn show(mut scope: Scope<'_>, show: &Show) {
    let at = format!("shows.{}", name(show.at));
    scope.open_book = matches!(show.at, Place::BookPage | Place::ChapterEnd | Place::TvPause);
    if let Some(book) = &show.book {
        chosen_is(&scope, book, &[ChoiceKind::Book], &at);
    }
    steps(&mut scope, &show.look, &show.work, &at, false);
    every(&scope, &show.parts, &at);
}
