use std::collections::HashSet;
use std::sync::Arc;

use axum::http::request::Parts;
use rusqlite::Connection;
use wordperch_library_api::catalog::query::{QueryCalls as _, View};
use wordperch_library_api::notebook::Notebook as _;
use wordperch_library_api::works::Works as _;
use wordperch_store::{Error, Result};

use super::Api;
use super::account::{Stop, token};
use super::catalog::{combined, reader};
use super::script_keys;
use crate::Services;

#[derive(Default)]
pub(super) struct KeyLimit(Option<View>);

#[derive(Debug, Default)]
pub(super) struct Kept(Option<(Vec<String>, Vec<String>)>);

pub(super) async fn of_request<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> std::result::Result<KeyLimit, Stop> {
    if !script_keys::of(parts).is_some_and(script_keys::KeyUse::is_limited) {
        return Ok(KeyLimit::default());
    }
    let token = token(api, parts, false).await?;
    let reader = reader(api, token, false).await?;
    Ok(KeyLimit(Some(combined(api, &reader).await?.view())))
}

impl KeyLimit {
    pub(super) fn of(view: &View) -> Self {
        Self(view.limit().cloned())
    }

    pub(super) fn view(&self) -> Option<&View> {
        self.0.as_ref()
    }

    pub(super) fn kept<S: Services>(&self, db: &Connection, principal: &str) -> Result<Kept> {
        let Some(view) = &self.0 else {
            return Ok(Kept::default());
        };
        let noted = S::LibraryNotebook::noted(db, principal)?;
        let books: HashSet<&str> = noted.iter().map(|noted| noted.book.as_str()).collect();
        let opened = opened::<S>(db, view, books)?;
        let editions: HashSet<String> = noted
            .iter()
            .filter(|noted| opened.contains(&noted.book))
            .map(|noted| noted.edition.clone())
            .collect();
        Ok(Kept(Some((
            opened.into_iter().collect(),
            editions.into_iter().collect(),
        ))))
    }

    pub(super) fn among<S: Services>(&self, db: &Connection, books: &[String]) -> Result<Option<HashSet<String>>> {
        let books = books.iter().map(String::as_str).collect();
        self.0.as_ref().map(|view| opened::<S>(db, view, books)).transpose()
    }

    pub(super) fn checks<S: Services>(
        &self,
        db: &Connection,
        code: &'static str,
        book: impl FnOnce(&Connection) -> Result<String>,
    ) -> Result<()> {
        let Some(view) = &self.0 else {
            return Ok(());
        };
        let book = book(db)?;
        if opened::<S>(db, view, HashSet::from([book.as_str()]))?.is_empty() {
            return Err(Error::Failure(code));
        }
        Ok(())
    }
}

impl Kept {
    pub(super) fn books(&self) -> Option<&[String]> {
        self.0.as_ref().map(|(books, _)| books.as_slice())
    }

    pub(super) fn editions(&self) -> Option<&[String]> {
        self.0.as_ref().map(|(_, editions)| editions.as_slice())
    }
}

fn opened<S: Services>(db: &Connection, view: &View, books: HashSet<&str>) -> Result<HashSet<String>> {
    let mut works = Vec::with_capacity(books.len());
    for book in books {
        works.push((book.to_owned(), S::LibraryWorks::canonical(db, book)?));
    }
    let asked: Vec<String> = works.iter().map(|(_, work)| work.clone()).collect();
    let seen: HashSet<String> = S::LibraryCatalogQuery::view_visible_books(view, db, &asked)?
        .into_iter()
        .collect();
    Ok(works
        .into_iter()
        .filter(|(_, work)| seen.contains(work))
        .map(|(book, _)| book)
        .collect())
}
