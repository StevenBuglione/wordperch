use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::marker::PhantomData;

use wordperch_core::java::Zone;
use wordperch_creations_api::format::{ChoiceKind, How, Source};
use wordperch_creations_api::library::{Library, Only, Row, Value, Wanted};
use wordperch_creations_api::limits;
use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_library_api::catalog::query::{Book, Brief, Query, View};
use wordperch_library_api::catalog::states::{BookState, States as _};
use wordperch_library_api::cover_checks::{CoverChecks as _, CoverState};
use wordperch_library_api::events::{BOOK_ADDED, BOOK_FINISHED};
use wordperch_library_api::highlights::Highlights as _;
use wordperch_library_api::shelves::{Shelf, Shelves as _};
use wordperch_store::{Connection, Error, Result};

use super::super::browse::{Read, within_shelf};
use super::super::catalog::Reader;
use crate::Services;

const COVERS: usize = 3;

struct States {
    all: HashMap<String, BookState>,
    read: Read,
}

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Place {
    pub(super) percent: Option<i64>,
    pub(super) words_left: Option<i64>,
    pub(super) minutes_left: Option<i64>,
}

pub(super) struct Collection {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) count: usize,
    pub(super) books: Vec<String>,
}

pub(super) struct Own<'a, S> {
    db: &'a Connection,
    reader: &'a Reader,
    view: &'a View,
    pace: i64,
    zone: &'a Zone,
    states: OnceCell<States>,
    shelves: OnceCell<Vec<Shelf>>,
    failed: RefCell<Option<Error>>,
    services: PhantomData<fn() -> S>,
}

fn both(one: Option<Vec<String>>, other: &[String]) -> Vec<String> {
    match one {
        None => other.to_vec(),
        Some(one) => {
            let other: HashSet<&String> = other.iter().collect();
            one.into_iter().filter(|id| other.contains(id)).collect()
        }
    }
}

fn either(one: Option<Vec<String>>, other: &[String]) -> Vec<String> {
    let mut all = one.unwrap_or_default();
    all.extend_from_slice(other);
    all
}

fn far_enough(states: &States, least: i64) -> Vec<String> {
    let far = |book: &&String| {
        let state = states.all.get(*book);
        state.is_some_and(|state| state.status == "finished" || i64::from(state.percent) >= least)
    };
    let started = states.read.reading.iter().chain(&states.read.finished);
    started.filter(far).cloned().collect()
}

fn narrowed(query: Query, only: &[Only], states: &States, pace: i64) -> Query {
    let mut query = query;
    let read = &states.read;
    let started = [read.reading.as_slice(), read.finished.as_slice()].concat();
    for test in only {
        let said = match &test.value {
            Value::Text(text) => text.as_str(),
            Value::Number(_) | Value::Day(_) | Value::YesNo(_) | Value::Book(_) => "",
        };
        let number = match test.value {
            Value::Number(number) => number,
            Value::Text(_) | Value::Day(_) | Value::YesNo(_) | Value::Book(_) => 0,
        };
        if let (Value::Book(book), "book", How::Is) = (&test.value, test.field.as_str(), test.how) {
            query.only = Some(both(query.only.take(), std::slice::from_ref(book)));
            continue;
        }
        match (test.field.as_str(), test.how, said) {
            ("state", How::Is, "not-started") => query.except = Some(either(query.except.take(), &started)),
            ("state", How::Is, "reading") => query.only = Some(both(query.only.take(), &read.reading)),
            ("state", How::Is, "finished") => query.only = Some(both(query.only.take(), &read.finished)),
            ("state", How::IsNot, "not-started") => query.only = Some(both(query.only.take(), &started)),
            ("state", How::IsNot, "reading") => query.except = Some(either(query.except.take(), &read.reading)),
            ("state", How::IsNot, "finished") => query.except = Some(either(query.except.take(), &read.finished)),
            ("percent", How::AtLeast, _) if number > 0 => {
                query.only = Some(both(query.only.take(), &far_enough(states, number)));
            }
            ("minutes", How::AtMost, _) => {
                let most = number.saturating_mul(pace);
                query.most_words = Some(query.most_words.map_or(most, |before| before.min(most)));
            }
            ("minutes", How::AtLeast, _) => {
                let least = number.saturating_sub(1).saturating_mul(pace).saturating_add(1);
                query.least_words = Some(query.least_words.map_or(least, |before| before.max(least)));
            }
            _ => {}
        }
    }
    query
}

fn text(row: &mut Row, name: &str, value: Option<&str>) {
    if let Some(value) = value {
        row.values.insert(name.to_owned(), Value::Text(value.to_owned()));
    }
}

fn number(row: &mut Row, name: &str, value: i64) {
    row.values.insert(name.to_owned(), Value::Number(value));
}

pub(super) const fn minutes(words: i64, pace: i64) -> i64 {
    (words + pace - 1) / pace
}

fn of_book(book: String) -> Row {
    let mut row = Row::default();
    row.values.insert("book".to_owned(), Value::Book(book));
    row
}

fn book_row(book: &Book, state: Option<&BookState>, pace: i64) -> Row {
    let mut row = Row::default();
    row.values.insert("book".to_owned(), Value::Book(book.id.clone()));
    text(&mut row, "title", Some(&book.title));
    text(&mut row, "title-key", Some(book.title.trim().to_lowercase().as_str()));
    text(&mut row, "author", book.author());
    let author = book.author().map(|author| author.trim().to_lowercase());
    text(&mut row, "author-key", author.as_deref());
    text(&mut row, "series", book.series_name.as_deref());
    text(&mut row, "language", book.language.as_deref());
    if book.pages > 0 {
        number(&mut row, "pages", i64::from(book.pages));
    }
    if book.word_count > 0 {
        number(&mut row, "words", book.word_count);
        number(&mut row, "minutes", minutes(book.word_count, pace));
    }
    let (state, percent) = match state.map(|state| (state.status, state.percent)) {
        Some(("finished", _)) => ("finished", 100),
        Some(("reading", percent)) => ("reading", i64::from(percent)),
        Some(_) | None => ("not-started", 0),
    };
    text(&mut row, "state", Some(state));
    number(&mut row, "percent", percent);
    row
}

impl<'a, S: Services> Own<'a, S> {
    pub(super) const fn new(db: &'a Connection, reader: &'a Reader, view: &'a View, zone: &'a Zone, pace: i64) -> Self {
        Self {
            db,
            reader,
            view,
            pace,
            zone,
            states: OnceCell::new(),
            shelves: OnceCell::new(),
            failed: RefCell::new(None),
            services: PhantomData,
        }
    }

    pub(super) fn sound(&self) -> Result<()> {
        self.failed.borrow_mut().take().map_or(Ok(()), Err)
    }

    fn or_failed<T: Default>(&self, found: Result<T>) -> T {
        found.unwrap_or_else(|error| {
            self.failed.borrow_mut().get_or_insert(error);
            T::default()
        })
    }

    fn states(&self) -> Result<&States> {
        if let Some(states) = self.states.get() {
            return Ok(states);
        }
        let all = S::LibraryCatalogStates::reading_states(self.db, &self.reader.grant.id, self.view.limit())?;
        let read = Read::of(&all);
        Ok(self.states.get_or_init(|| States { all, read }))
    }

    pub(super) fn reading(&self, book: &str) -> Result<Option<Place>> {
        let state = self.states()?.all.get(book);
        let Some(state) = state.filter(|state| state.status == "reading") else {
            return Ok(None);
        };
        if state.started_in.is_some() {
            return Ok(Some(Place::default()));
        }
        let book = book.to_owned();
        let told = S::LibraryCatalogStates::summaries(self.db, &self.reader.grant.id, std::slice::from_ref(&book))?;
        let left = told.get(&book).filter(|told| told.checkpoint).map(|told| told.position);
        Ok(Some(Place {
            percent: Some(i64::from(state.percent)),
            words_left: left.map(|left| i64::from(left.words_left)),
            minutes_left: left.map(|left| i64::from(left.minutes_left)),
        }))
    }

    pub(super) fn shelves(&self) -> Result<&[Shelf]> {
        if let Some(shelves) = self.shelves.get() {
            return Ok(shelves);
        }
        let reader = self.reader;
        let listed = S::LibraryShelves::list(self.db, &reader.grant.id, &reader.connection, None)?;
        let all = listed.mine.into_iter().chain(listed.shared).collect();
        Ok(self.shelves.get_or_init(|| all))
    }

    fn holds(kind: ChoiceKind, shelf: &Shelf) -> bool {
        match kind {
            ChoiceKind::Collection => !shelf.smart(),
            ChoiceKind::OwnCollection => shelf.mine && !shelf.smart(),
            ChoiceKind::Shelf
            | ChoiceKind::Book
            | ChoiceKind::Connection
            | ChoiceKind::Minutes
            | ChoiceKind::Number
            | ChoiceKind::Lines
            | ChoiceKind::Weekday => true,
        }
    }

    pub(super) fn collections(&self, kind: ChoiceKind) -> Result<Vec<Collection>> {
        let read = &self.states()?.read;
        let mut all = Vec::new();
        for shelf in self.shelves()?.iter().filter(|shelf| Self::holds(kind, shelf)) {
            let sorted = Query {
                sort: "shelf".to_owned(),
                ..Query::default()
            };
            let query = within_shelf::<S>(self.db, self.reader, &shelf.id, read, self.pace, sorted)?;
            let mut books = S::LibraryCatalogQuery::view_ids(self.view, self.db, &query)?;
            let count = books.len();
            books.truncate(COVERS);
            all.push(Collection {
                id: shelf.id.clone(),
                name: shelf.name.clone(),
                count,
                books,
            });
        }
        Ok(all)
    }

    pub(super) fn named(&self, ids: &[String]) -> Result<HashMap<String, Brief>> {
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        Ok(S::LibraryCatalogQuery::view_briefs(self.view, self.db, &ids)?)
    }

    pub(super) fn covers(&self, ids: &[String]) -> Result<HashMap<String, CoverState>> {
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        Ok(S::LibraryCoverChecks::cover_states(
            self.db,
            &self.reader.grant.id,
            &ids,
        )?)
    }

    pub(super) fn some(&self, many: usize) -> Result<Vec<String>> {
        let mut read: Vec<(&String, i64)> = self
            .states()?
            .all
            .iter()
            .map(|(book, state)| (book, state.recency))
            .collect();
        read.sort_by_key(|(book, at)| (std::cmp::Reverse(*at), *book));
        let newest: Vec<String> = read.into_iter().take(2 * many).map(|(book, _)| book.clone()).collect();
        let known = self.named(&newest)?;
        let mut all: Vec<String> = newest.into_iter().filter(|book| known.contains_key(book)).collect();
        if all.len() < many {
            let query = Query {
                except: Some(all.clone()),
                limit: i64::try_from(many).unwrap_or(i64::MAX),
                ..Query::default()
            };
            let more = S::LibraryCatalogQuery::view_books(self.view, self.db, &query)?.rows;
            all.extend(more.into_iter().map(|book| book.id));
        }
        all.truncate(many);
        Ok(all)
    }

    pub(super) fn finished(&self, most: usize) -> Result<Vec<String>> {
        let states = self.states()?;
        let when = |book: &String| states.all.get(book).map_or(0, |state| state.recency);
        let mut finished = states.read.finished.clone();
        finished.sort_by_key(|book| std::cmp::Reverse(when(book)));
        finished.truncate(most);
        Ok(finished)
    }

    pub(super) fn lately(&self, kind: &str, most: usize) -> Result<Vec<Row>> {
        let ids: Vec<String> = match kind {
            BOOK_FINISHED => self.finished(most)?,
            BOOK_ADDED => {
                let query = Query {
                    limit: i64::try_from(most).unwrap_or(i64::MAX),
                    ..Query::default()
                };
                let found = S::LibraryCatalogQuery::view_books(self.view, self.db, &query)?.rows;
                found.into_iter().map(|book| book.id).collect()
            }
            _ => Vec::new(),
        };
        let known = self.named(&ids)?;
        Ok(ids
            .into_iter()
            .filter(|id| known.contains_key(id))
            .map(of_book)
            .collect())
    }

    pub(super) fn happened(&self, kind: &str, book: &str) -> Result<Option<Row>> {
        let book = book.to_owned();
        let known = matches!(kind, BOOK_FINISHED | BOOK_ADDED) && !self.named(std::slice::from_ref(&book))?.is_empty();
        Ok(known.then(|| of_book(book)))
    }

    fn books(&self, asked: &Wanted<'_>) -> Result<Vec<Row>> {
        let states = self.states()?;
        let all = Query {
            sort: if asked.shelf.is_some() { "shelf" } else { "added" }.to_owned(),
            limit: i64::try_from(limits::LOOKED).unwrap_or(i64::MAX),
            ..Query::default()
        };
        let within = match &asked.shelf {
            Some(chosen) => within_shelf::<S>(self.db, self.reader, chosen, &states.read, self.pace, all)?,
            None => all,
        };
        let query = narrowed(within, &asked.only, states, self.pace);
        let found = S::LibraryCatalogQuery::view_books(self.view, self.db, &query)?.rows;
        let row = |(place, book): (i64, &Book)| {
            let mut row = book_row(book, states.all.get(&book.id), self.pace);
            if asked.shelf.is_some() {
                number(&mut row, "shelf-place", place);
            }
            row
        };
        Ok((1..).zip(&found).map(row).collect())
    }

    pub(super) fn highlights(&self, most: usize) -> Result<Vec<Row>> {
        let newest = S::LibraryHighlights::newest(self.db, &self.reader.grant.id, most)?;
        let mut ids: Vec<String> = newest.iter().map(|line| line.book.clone()).collect();
        ids.sort_unstable();
        ids.dedup();
        let seen = S::LibraryCatalogQuery::view_visible_books(self.view, self.db, &ids)?;
        let seen: HashSet<String> = seen.into_iter().collect();
        let row = |line: wordperch_library_api::highlights::Newest| {
            let mut row = Row::default();
            text(&mut row, "quote", Some(line.quote.trim()));
            text(&mut row, "note", Some(&line.note));
            if let Some(chapter) = line.chapter {
                number(&mut row, "chapter", i64::from(chapter));
            }
            let day = Value::Day(self.zone.day_of(line.created_at));
            row.values.insert("made".to_owned(), day);
            row.values.insert("book".to_owned(), Value::Book(line.book));
            row
        };
        Ok(newest
            .into_iter()
            .filter(|line| seen.contains(&line.book))
            .map(row)
            .collect())
    }
}

impl<S: Services> Library for Own<'_, S> {
    fn rows(&self, wanted: &Wanted<'_>) -> Vec<Row> {
        match wanted.source {
            Source::Books => self.or_failed(self.books(wanted)),
            Source::Highlights => self.or_failed(self.highlights(limits::LOOKED)),
            Source::Notes
            | Source::Words
            | Source::Chapters
            | Source::People
            | Source::Places
            | Source::Passages
            | Source::List(_) => Vec::new(),
        }
    }

    fn reach(&self, _: &str) -> u32 {
        0
    }

    fn still_there(&self, choice: ChoiceKind, chosen: &Value) -> bool {
        match (choice, chosen) {
            (ChoiceKind::Shelf | ChoiceKind::Collection | ChoiceKind::OwnCollection, Value::Text(id)) => {
                let ours = |shelf: &Shelf| shelf.id == *id && Self::holds(choice, shelf);
                let found = self.shelves().map(|all| all.iter().any(ours));
                self.or_failed(found)
            }
            (ChoiceKind::Book, Value::Book(id)) => {
                let found = self.named(std::slice::from_ref(id));
                self.or_failed(found.map(|found| found.contains_key(id)))
            }
            (ChoiceKind::Minutes | ChoiceKind::Number | ChoiceKind::Lines | ChoiceKind::Weekday, _) => true,
            (
                ChoiceKind::Shelf
                | ChoiceKind::Book
                | ChoiceKind::Collection
                | ChoiceKind::OwnCollection
                | ChoiceKind::Connection,
                _,
            ) => false,
        }
    }
}
