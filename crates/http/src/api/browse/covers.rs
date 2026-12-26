use std::collections::{HashMap, HashSet};

use axum::http::{StatusCode, Uri};
use rusqlite::Connection;
use serde::Serialize;
use wordperch_library_api::catalog::query::{Grouping, Query, QueryCalls as _, View};
use wordperch_library_api::catalog::states::{BookState, States as _};
use wordperch_library_api::cover_checks::CoverChecks as _;

use super::super::account::Stop;
use super::super::catalog::Reader;
use super::super::support::{error, query as param};
use super::series::missing;
use super::shelf::{Lists, Owner, shelf_query, split};
use crate::Services;

const MOST_COVERS: usize = 3;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::api) struct CoverRow {
    id: String,
    title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    author: Option<String>,
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    progress_percent: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cover_state: Option<&'static str>,
}

pub(in crate::api) fn shelf_covers<S: Services>(
    db: &Connection,
    reader: &Reader,
    view: &View,
    shelves: &[String],
    many: usize,
) -> wordperch_store::Result<HashMap<String, Vec<CoverRow>>> {
    let owner = Owner {
        principal: &reader.grant.id,
        connection: &reader.connection,
    };
    let states = S::LibraryCatalogStates::reading_states(db, owner.principal, view.limit())?;
    let (reading, finished) = split(&states);
    let lists = Lists {
        reading: &reading,
        finished: &finished,
        recorded: &[],
    };
    let mut held = Vec::with_capacity(shelves.len());
    for shelf in shelves {
        let asked = Query {
            sort: "shelf".into(),
            ..Query::default()
        };
        let query = shelf_query::<S>(db, owner, shelf, asked, lists, None)?;
        held.push((shelf.clone(), S::LibraryCatalogQuery::view_ids(view, db, &query)?));
    }
    let picker = Picker {
        db,
        view,
        principal: owner.principal,
        states: &states,
        many,
    };
    Ok(picker.rows::<S>(held)?)
}

#[derive(Debug, Default)]
pub(in crate::api) struct Shown {
    pub(in crate::api) covers: Option<Vec<CoverRow>>,
    pub(in crate::api) missing: Option<Vec<i64>>,
}

pub(in crate::api) fn covers_asked(uri: &Uri) -> Result<Option<usize>, Stop> {
    let Some(asked) = param(uri, "covers") else {
        return Ok(None);
    };
    asked
        .parse()
        .ok()
        .filter(|many| (1..=MOST_COVERS).contains(many))
        .map(Some)
        .ok_or_else(|| Stop::Reply(error(StatusCode::UNPROCESSABLE_ENTITY, "invalid_catalog_query")))
}

pub(in crate::api) struct Picker<'a> {
    pub(in crate::api) db: &'a Connection,
    pub(in crate::api) view: &'a View,
    pub(in crate::api) principal: &'a str,
    pub(in crate::api) states: &'a HashMap<String, BookState>,
    pub(in crate::api) many: usize,
}

impl Picker<'_> {
    fn status(&self, book: &str) -> &'static str {
        self.states.get(book).map_or("unread", |state| state.status)
    }

    fn pick<'b>(&self, books: &[&'b str]) -> Vec<&'b str> {
        let recency = |book: &str| self.states.get(book).map_or(0, |state| state.recency);
        let current = books
            .iter()
            .enumerate()
            .filter(|(_, book)| self.status(book) == "reading")
            .min_by_key(|(_, book)| std::cmp::Reverse(recency(book)));
        let after = current.map_or(0, |(at, _)| at + 1);
        let unfinished = |book: &&&str| self.status(book) != "finished" && current.is_none_or(|(_, now)| now != *book);
        let next = books
            .iter()
            .skip(after)
            .find(unfinished)
            .or_else(|| books.iter().find(unfinished));
        let mut picked: Vec<&'b str> = Vec::with_capacity(self.many);
        for book in current.map(|(_, book)| book).into_iter().chain(next).chain(books) {
            if picked.len() == self.many {
                break;
            }
            if !picked.contains(book) {
                picked.push(book);
            }
        }
        picked
    }

    pub(in crate::api) fn rows<S: Services>(
        &self,
        groups: Vec<(String, Vec<String>)>,
    ) -> rusqlite::Result<HashMap<String, Vec<CoverRow>>> {
        let picked: Vec<(String, Vec<String>)> = groups
            .into_iter()
            .map(|(group, books)| {
                let books: Vec<&str> = books.iter().map(String::as_str).collect();
                let picked = self.pick(&books).into_iter().map(str::to_owned).collect();
                (group, picked)
            })
            .collect();
        let wanted: HashSet<&str> = picked.iter().flat_map(|(_, books)| books).map(String::as_str).collect();
        let wanted: Vec<&str> = wanted.into_iter().collect();
        let briefs = S::LibraryCatalogQuery::view_briefs(self.view, self.db, &wanted)?;
        let covers = S::LibraryCoverChecks::cover_states(self.db, self.principal, &wanted)?;
        let row = |id: &String| {
            let brief = briefs.get(id)?;
            Some(CoverRow {
                title: brief.title.clone(),
                author: brief.author.clone(),
                status: self.status(id),
                progress_percent: self
                    .states
                    .get(id)
                    .filter(|state| state.started_in.is_none() && state.percent > 0)
                    .map(|state| state.percent),
                cover_state: covers.get(id).map(|state| state.name()),
                id: id.clone(),
            })
        };
        Ok(picked
            .iter()
            .map(|(group, books)| (group.clone(), books.iter().filter_map(row).collect::<Vec<_>>()))
            .filter(|(_, rows)| !rows.is_empty())
            .collect())
    }

    pub(in crate::api) fn groups<S: Services>(
        &self,
        by: Grouping,
        only: Option<&[String]>,
        hide_missing: bool,
    ) -> rusqlite::Result<HashMap<String, Shown>> {
        let mut shown: HashMap<String, Shown> = HashMap::new();
        let mut books = Vec::new();
        for group in S::LibraryCatalogQuery::view_groups(self.view, self.db, by, only)? {
            if by == Grouping::Series && !hide_missing {
                let owned: Vec<Option<f64>> = group.books.iter().map(|book| book.number).collect();
                let lacking = missing(&owned, group.expected);
                shown.entry(group.id.clone()).or_default().missing = Some(lacking).filter(|m| !m.is_empty());
            }
            books.push((group.id, group.books.into_iter().map(|book| book.id).collect()));
        }
        for (group, rows) in self.rows::<S>(books)? {
            shown.entry(group).or_default().covers = Some(rows);
        }
        Ok(shown)
    }
}
