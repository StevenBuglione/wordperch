mod authors;
mod decisions;
mod namesakes;
mod series;
#[cfg(test)]
mod tests;

use std::collections::HashSet;

use rusqlite::Connection;
use sha2::{Digest as _, Sha256};
use wordperch_library_api::catalog::query::{Scope, View};
use wordperch_library_api::tidy::{
    About, Certainty, Decision, MOST_SUGGESTED, Namesakes, Place, Reason, Recorded, Side, Suggestion, Tidied, Tidy,
};
use wordperch_store::{Result, Sqlite};

use crate::Library;
use decisions::Decided;

impl Tidy<Sqlite> for Library {
    #[inline]
    fn look(db: &Connection, active: &str, recorded: &[Recorded]) -> Result<Tidied> {
        look(db, &whole(db, active)?, recorded)
    }

    #[inline]
    fn namesakes(db: &Connection, active: &str, recorded: &[Recorded]) -> Result<Vec<Namesakes>> {
        namesakes::find(db, &whole(db, active)?, recorded)
    }

    #[inline]
    fn shown_to(db: &Connection, library: &Place, readers: Vec<String>) -> Result<Option<Vec<String>>> {
        namesakes::shown_to(db, library, readers)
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
    let id = told
        .finalize()
        .first_chunk()
        .map_or_else(String::new, |start| format!("{:032x}", u128::from_be_bytes(*start)));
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

fn whole(db: &Connection, active: &str) -> Result<View> {
    let mut sources: Vec<Scope> = Vec::new();
    let mut found = db.prepare_cached(
        "SELECT DISTINCT s.connection_id,CAST(s.library_id AS TEXT) FROM catalog_series s
         WHERE (s.connection_id IN (?1,'native-folders')
                OR EXISTS(SELECT 1 FROM library_member m WHERE m.connection_id=s.connection_id))
            AND NOT EXISTS(SELECT 1 FROM library_member m WHERE m.enabled=0
                AND m.connection_id IN (s.connection_id,CAST(s.library_id AS TEXT)))
         ORDER BY s.connection_id<>?1,s.connection_id,2",
    )?;
    let mut rows = found.query([active])?;
    while let Some(row) = rows.next()? {
        let (connection, section): (String, String) = (row.get(0)?, row.get(1)?);
        match sources.last_mut() {
            Some(scope) if scope.connection == connection => scope.sections.push(section),
            _ => sources.push(Scope {
                connection,
                sections: vec![section],
                age: None,
                listed: None,
            }),
        }
    }
    Ok(View { sources, by_key: false })
}

fn books(suggestion: &Suggestion) -> usize {
    suggestion.sides.iter().map(|side| side.books).sum()
}
