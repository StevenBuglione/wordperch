use crate::Services;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use wordperch_library_api::home::books::Books as _;
use wordperch_library_api::home::shelves::Shelves as _;
use wordperch_reading_api::account::Account as _;
use wordperch_reading_api::marks::MarksCalls as _;

use rusqlite::Connection;
use wordperch_library_api::home::books::{Book, Every};
use wordperch_library_api::home::shelves;
use wordperch_library_api::home::shelves::{DEFAULT_WPM, History};
use wordperch_store::Result;

use super::page::{Ask, Listed, last_read};
use super::{BookSet, Curated, Inputs, State, age_key, lock};

pub(super) fn every<S: Services>(state: &State, db: &Connection, keeps: bool) -> Result<Arc<Every>> {
    let version = state.version.load(Ordering::Acquire);
    if keeps
        && let Some((at, kept)) = lock(&state.every).as_ref()
        && *at == version
    {
        return Ok(Arc::clone(kept));
    }
    let built = Arc::new(Every::new(S::LibraryHomeBooks::every_book(db)?));
    if keeps {
        *lock(&state.every) = Some((version, Arc::clone(&built)));
    }
    Ok(built)
}

#[derive(Default)]
struct Placements<'a> {
    open: HashSet<&'a str>,
    books: HashMap<&'a str, i64>,
}

impl<'a> Placements<'a> {
    fn of(all: &[&'a Book]) -> Self {
        let targets: HashSet<&str> = all.iter().filter_map(|b| b.shown_in.as_deref()).collect();
        if targets.is_empty() {
            return Self::default();
        }
        let open = all
            .iter()
            .filter(|b| b.shown_in.is_none() && targets.contains(b.upstream_series.as_str()))
            .map(|b| b.upstream_series.as_str())
            .chain(all.iter().filter(|b| b.settled).filter_map(|b| b.shown_in.as_deref()))
            .collect();
        let mut placements = Self {
            open,
            books: HashMap::new(),
        };
        let left: HashSet<&str> = all
            .iter()
            .filter(|b| placements.series(b) != b.upstream_series)
            .map(|b| b.upstream_series.as_str())
            .collect();
        for b in all {
            let series = placements.series(b);
            if placements.open.contains(series) || left.contains(series) {
                *placements.books.entry(series).or_default() += 1;
            }
        }
        placements
    }

    fn series<'b>(&self, book: &'b Book) -> &'b str {
        book.shown_in
            .as_deref()
            .filter(|series| self.open.contains(series))
            .unwrap_or(&book.upstream_series)
    }

    fn books(&self, book: &Book) -> i64 {
        self.books.get(self.series(book)).copied().unwrap_or(book.series_books)
    }

    fn shown(&self, book: &Book) -> Book {
        Book {
            upstream_series: self.series(book).to_owned(),
            series_books: self.books(book),
            ..book.clone()
        }
    }
}

fn book_set(state: &State, every: &[Book], ask: &Ask, version: u64) -> Arc<BookSet> {
    let libraries = ask.library_ids();
    let key = (libraries, age_key(ask.age), ask.shown.clone());
    if ask.keeps
        && let Some((at, kept)) = lock(&state.sets).get(&key)
        && *at == version
    {
        return Arc::clone(kept);
    }
    let mut all: Vec<&Book> = every
        .iter()
        .filter(|b| b.allowed(&key.0, ask.age, &ask.shown))
        .collect();
    all.sort_by_key(|b| key.0.iter().position(|id| *id == b.library_id));
    let mut seen = HashSet::new();
    all.retain(|b| seen.insert(b.id.as_str()));
    let placements = Placements::of(&all);
    let books = all
        .iter()
        .map(|b| shelves::Book {
            id: b.id.clone(),
            series: placements.series(b).to_owned(),
            series_books: placements.books(b),
            position: b.position,
            words: b.word_count,
            writers: b.writer_ids(),
            genres: b.genres.iter().chain(&b.tags).cloned().collect(),
            title: b.title.clone(),
            number: b.number,
            gathered: placements.series(b) != b.upstream_series,
        })
        .collect();
    let set = Arc::new(BookSet {
        by_id: all.iter().map(|b| (b.id.clone(), placements.shown(b))).collect(),
        books,
    });
    if ask.keeps {
        let mut sets = lock(&state.sets);
        if sets.len() > 32 {
            sets.clear();
        }
        sets.insert(key, (version, Arc::clone(&set)));
    }
    set
}

fn history<S: Services>(db: &Connection, ask: &Ask, listed: &Listed) -> Result<History> {
    let principal = &ask.reader.grant.id;
    let mut finished = S::ReadingMarks::marked(db, principal, "finished")?;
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
    let events = S::ReadingMarks::finish_order(db, principal)?;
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
    let mut taken = S::ReadingMarks::marked(db, principal, "hidden")?;
    taken.extend(S::ReadingMarks::marked(db, principal, "next")?);
    Ok(History {
        finished,
        started,
        touched,
        taken,
        last_finished: last,
    })
}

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

pub(super) fn rows<S: Services>(
    state: &State,
    db: &Connection,
    ask: &Ask,
    listed: &Listed,
    every: &[Book],
    now: i64,
) -> Result<Curated> {
    let principal = &ask.reader.grant.id;
    let history = history::<S>(db, ask, listed)?;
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
    let preferences = S::ReadingAccount::preferences(db, principal)?;
    let missing_notes = preferences
        .values
        .get("library.missingVolumes")
        .and_then(|v| v.as_str())
        != Some("hide");
    let version = state.version.load(Ordering::Acquire);
    let libraries = ask.library_ids();
    let inputs = Inputs {
        catalog: version,
        libraries,
        age: age_key(ask.age),
        shown: ask.shown.clone(),
        day: ask.day,
        hour: now / 3600,
        wpm: ask.wpm,
        history: as_sets(&history),
        themes: themes.clone(),
        language: ask.language,
        missing_notes,
    };
    if ask.keeps
        && let Some((kept, rows)) = lock(&state.curated).get(principal)
        && *kept == inputs
    {
        return Ok(Arc::clone(rows));
    }
    let set = book_set(state, every, ask, version);
    let curated = S::LibraryHomeShelves::curate(&shelves::Ask {
        reader: principal,
        day: ask.day,
        now,
        wpm: ask.wpm.unwrap_or(DEFAULT_WPM),
        books: &set.books,
        history: &history,
        themes: &themes,
        missing_notes,
        language: ask.language,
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
        lock(&state.curated).insert(principal.clone(), (inputs, Arc::clone(&rows)));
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
