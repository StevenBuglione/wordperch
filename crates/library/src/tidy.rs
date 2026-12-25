mod authors;
mod decisions;
mod series;
#[cfg(test)]
mod tests;

use std::collections::HashSet;

use rusqlite::Connection;
use sha2::{Digest as _, Sha256};
use wordperch_library_api::catalog::query::View;
use wordperch_library_api::tidy::{
    About, Certainty, Decision, MOST_SUGGESTED, Place, Reason, Recorded, Side, Step, Suggestion, Tidied, Tidy,
};
use wordperch_store::{Result, Sqlite};

use crate::Library;
use decisions::Decided;

impl Tidy<Sqlite> for Library {
    #[inline]
    fn look(db: &Connection, view: &View, recorded: &[Recorded]) -> Result<Tidied> {
        look(db, view, recorded)
    }

    #[inline]
    fn decide(db: &Connection, suggestion: &Suggestion, decision: Decision, now: i64) -> Result<()> {
        decisions::decide(db, suggestion, decision, now)
    }

    #[inline]
    fn undo(db: &Connection, step: &str) -> Result<bool> {
        decisions::undo(db, step)
    }
}

type Apart = HashSet<(Place, Place)>;

fn are_apart(apart: &Apart, a: &Place, b: &Place) -> bool {
    apart.contains(&(a.clone(), b.clone())) || apart.contains(&(b.clone(), a.clone()))
}

fn suggestion(
    about: About,
    certainty: Certainty,
    sides: Vec<Side>,
    stays: impl Fn(&Side) -> (bool, usize),
    why: Vec<Reason>,
) -> Suggestion {
    let mut places: Vec<&Place> = sides.iter().map(|side| &side.place).collect();
    places.sort();
    let mut told = Sha256::new();
    told.update(about.name());
    for place in places {
        for part in [&place.connection, &place.id] {
            told.update([0]);
            told.update(part);
        }
    }
    let id = told.finalize().iter().take(16).map(|byte| format!("{byte:02x}")).collect();
    let mut best = 0;
    for (at, side) in sides.iter().enumerate() {
        if sides.get(best).is_some_and(|known| stays(side) > stays(known)) {
            best = at;
        }
    }
    Suggestion {
        id,
        about,
        certainty,
        sides,
        stays: best,
        why,
    }
}

fn look(db: &Connection, view: &View, recorded: &[Recorded]) -> Result<Tidied> {
    let decided = Decided::read(db)?;
    let authors = authors::shown(db, view)?;
    let series = series::shown(db, view)?;
    let mut suggestions = authors::suggest(&authors, recorded, &decided.apart(About::Author));
    suggestions.extend(series::suggest(&series, &decided.apart(About::Series)));
    suggestions.sort_by_key(|one| (one.certainty, std::cmp::Reverse(books(one))));
    suggestions.truncate(MOST_SUGGESTED);
    let steps = decisions::steps(db, |about, place| match about {
        About::Author => authors.iter().find(|side| side.place == *place),
        About::Series => series.iter().map(|one| &one.side).find(|side| side.place == *place),
    })?;
    Ok(Tidied { suggestions, steps })
}

fn books(suggestion: &Suggestion) -> usize {
    suggestion.sides.iter().map(|side| side.books).sum()
}
