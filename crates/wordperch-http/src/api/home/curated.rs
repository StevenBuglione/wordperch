//! Home's curated rows (#99) and what they are worked out from, kept per catalogue version (Kotlin `curatedRows`,
//! `homeBookSets` and `Catalog.everyBook`'s snapshot): a reader coming back to Home with the same library, history,
//! day and hour gets the rows they were shown, without a pass over every book.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use rusqlite::Connection;
use wordperch_accounts::Result;
use wordperch_library::home::books::{self, Book};
use wordperch_library::home::shelves::{self, DEFAULT_WPM, History};
use wordperch_reading::{account, marks};

use super::page::{Ask, Listed, last_read};
use super::{BookSet, Curated, Inputs, State, age_key, lock};

/// Every book in every library (`everyBook`), once per catalogue version.
pub(super) fn every(state: &State, db: &Connection, keeps: bool) -> Result<Arc<Vec<Book>>> {
    let version = state.version.load(Ordering::Acquire);
    if keeps
        && let Some((at, kept)) = lock(&state.every).as_ref()
        && *at == version
    {
        return Ok(kept.clone());
    }
    let built = Arc::new(books::every_book(db)?);
    if keeps {
        *lock(&state.every) = Some((version, built.clone()));
    }
    Ok(built)
}

/// Every book readers with these libraries and age limit may see, as Home's rules read them (`homeBooks`).
fn book_set(state: &State, every: &[Book], ask: &Ask, version: u64) -> Arc<BookSet> {
    let mut libraries = ask.library_ids();
    libraries.sort();
    let key = (libraries, age_key(ask.age));
    if ask.keeps
        && let Some((at, kept)) = lock(&state.sets).get(&key)
        && *at == version
    {
        return kept.clone();
    }
    // A work with copies in several libraries the reader sees counts once, as the first library's (#187).
    let active = &ask.reader.connection;
    let mut all: Vec<&Book> = every.iter().filter(|b| b.allowed(&key.0, ask.age)).collect();
    all.sort_by_key(|b| b.connection != *active);
    let mut seen = HashSet::new();
    all.retain(|b| seen.insert(b.id.as_str()));
    let books = all
        .iter()
        .map(|b| shelves::Book {
            id: b.id.clone(),
            series: b.upstream_series.clone(),
            series_books: b.series_books,
            position: b.position,
            words: b.word_count,
            writers: b.writers.iter().map(|(id, _)| id.clone()).collect(),
            genres: b.genres.iter().chain(&b.tags).cloned().collect(),
            title: b.title.clone(),
            number: b.number,
        })
        .collect();
    let set = Arc::new(BookSet {
        by_id: all.into_iter().map(|b| (b.id.clone(), b.clone())).collect(),
        books,
    });
    if ask.keeps {
        let mut sets = lock(&state.sets);
        if sets.len() > 32 {
            sets.clear();
        }
        sets.insert(key, (version, set.clone()));
    }
    set
}

/// What the reader has done, as the rules read it: finished, started and when, hidden or queued, finished last.
fn history(db: &Connection, ask: &Ask, listed: &Listed) -> Result<History> {
    let principal = &ask.reader.grant.id;
    let mut finished = marks::marked(db, principal, "finished")?;
    for (id, p) in &listed.ordered {
        if p.pages > 0 && p.pages_read >= p.pages && !finished.contains(id) {
            finished.push(id.clone());
        }
    }
    let mut started: Vec<String> = Vec::new();
    let mut touched: HashMap<String, i64> = HashMap::new();
    for (book, at) in listed.started.iter().chain(&listed.kavita_only) {
        if touched.insert(book.id.clone(), *at).is_none() {
            started.push(book.id.clone());
        }
    }
    // The book finished last: from the reader's own finishes, else Kavita's last reading of a finished book.
    let events: Vec<String> = db
        .prepare("SELECT book_id, at FROM reader_finish_event WHERE principal_id=? ORDER BY at")?
        .query_map([principal], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let last = events.into_iter().rev().find(|id| finished.contains(id)).or_else(|| {
        let mut best: Option<(&String, i64)> = None;
        for id in finished.iter().filter(|id| last_read(&listed.progress, id) > 0) {
            let at = last_read(&listed.progress, id);
            if best.is_none_or(|(_, b)| at > b) {
                best = Some((id, at));
            }
        }
        best.map(|(id, _)| id.clone())
    });
    let mut taken = marks::marked(db, principal, "hidden")?;
    taken.extend(marks::marked(db, principal, "next")?);
    Ok(History {
        finished,
        started,
        touched,
        taken,
        last_finished: last,
    })
}

/// `history` as Kotlin's sets compare: without order or repeats.
fn as_sets(history: &History) -> History {
    let set = |list: &[String]| {
        let mut out = list.to_vec();
        out.sort();
        out.dedup();
        out
    };
    History {
        finished: set(&history.finished),
        started: set(&history.started),
        touched: history.touched.clone(),
        taken: set(&history.taken),
        last_finished: history.last_finished.clone(),
    }
}

/// The reader's curated rows, each with its books' catalogue rows.
pub(super) fn rows(
    state: &State,
    db: &Connection,
    ask: &Ask,
    listed: &Listed,
    every: &[Book],
    now: i64,
) -> Result<Curated> {
    let principal = &ask.reader.grant.id;
    let history = history(db, ask, listed)?;
    let themes: Vec<shelves::Theme> = ask
        .edition
        .iter()
        .flat_map(|e| &e.rows)
        .map(|r| shelves::Theme {
            theme: r.theme.clone(),
            title: r.title.clone(),
            why: r.why.clone(),
            accent: r.accent.clone(),
            books: r.books.clone(),
            lead: r.lead,
            pinned: r.pinned,
        })
        .collect();
    let preferences = account::preferences(db, principal)?;
    let missing_notes = preferences
        .values
        .get("library.missingVolumes")
        .and_then(|v| v.as_str())
        != Some("hide");
    let version = state.version.load(Ordering::Acquire);
    let mut libraries = ask.library_ids();
    libraries.sort();
    let inputs = Inputs {
        catalog: version,
        libraries,
        age: age_key(ask.age),
        day: ask.day,
        hour: now / 3600,
        wpm: ask.wpm,
        history: as_sets(&history),
        themes: themes.clone(),
        missing_notes,
    };
    if ask.keeps
        && let Some((kept, rows)) = lock(&state.curated).get(principal)
        && *kept == inputs
    {
        return Ok(rows.clone());
    }
    let set = book_set(state, every, ask, version);
    let curated = shelves::curate(&shelves::Ask {
        reader: principal,
        day: ask.day,
        now,
        wpm: ask.wpm.unwrap_or(DEFAULT_WPM),
        books: &set.books,
        history: &history,
        themes: &themes,
        missing_notes,
    });
    let rows: Curated = Arc::new(
        curated
            .into_iter()
            .map(|row| {
                let picked = row.books.iter().filter_map(|id| set.by_id.get(id).cloned()).collect();
                (row, picked)
            })
            .collect(),
    );
    if ask.keeps {
        lock(&state.curated).insert(principal.clone(), (inputs, rows.clone()));
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn histories_compare_as_sets() {
        let one = History {
            finished: vec!["b".into(), "a".into()],
            started: vec!["c".into()],
            ..History::default()
        };
        let two = History {
            finished: vec!["a".into(), "b".into(), "a".into()],
            started: vec!["c".into()],
            ..History::default()
        };
        assert_eq!(as_sets(&one), as_sets(&two));
        assert_ne!(one, two);
    }
}
