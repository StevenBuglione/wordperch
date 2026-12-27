use std::cmp::Reverse;
use std::sync::Arc;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_intelligence_api::assistant::scope::ScopeCalls as _;
use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_library_api::catalog::search::Search as _;
use wordperch_library_api::catalog::states::States as _;
use wordperch_library_api::copies::{Copies as _, Gone};
use wordperch_library_api::notes::Notes as _;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::Response;
use serde::Serialize;
use wordperch_core::names::fold;
use wordperch_core::utf16;
use wordperch_intelligence_api::rules::xray::PersonResult;
use wordperch_intelligence_api::rules::xray::people_matching;

use wordperch_library_api::catalog::query::{Query, View};
use wordperch_store::{Error, now};

use super::Api;
use super::account::{Stop, early, ok, token};
use super::book::with_book_titled;
use super::browse::{
    AuthorRow, Picker, SeriesGroup, ShelfBook, add_own_facts, cover_authors, cover_series, covers_asked, live_search,
    series_groups, shelf_book, view,
};
use super::catalog::{Reader, reader};
use super::detail::may_know_of_gone;
use super::support::{error, failure, query as param};
use crate::Ports;
use crate::Services;

const MAX_QUERY: usize = 100;
const STARTED: usize = 6;
const MOST_GONE: usize = 10;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Results {
    query: String,
    top: Option<ShelfBook>,
    pub(super) books: Vec<ShelfBook>,
    series: Vec<SeriesGroup>,
    authors: Vec<AuthorRow>,
    suggestion: Option<String>,
    people: Vec<PersonResult>,
}

impl Results {
    fn empty(query: String) -> Self {
        Self {
            query,
            top: None,
            books: Vec::new(),
            series: Vec::new(),
            authors: Vec::new(),
            suggestion: None,
            people: Vec::new(),
        }
    }
}

pub(super) async fn search<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    let token = early(token(api, parts, display).await)?;
    let query = utf16::trim(&param(&parts.uri, "query").unwrap_or_default()).to_owned();
    if utf16::utf16_len(&query) > MAX_QUERY {
        return Err(Stop::Reply(if display {
            failure(&Error::Failure("invalid_catalog_cursor"))
        } else {
            error(StatusCode::UNPROCESSABLE_ENTITY, "invalid_catalog_query")
        }));
    }
    let covers = covers_asked(&parts.uri)?;
    let reader = reader(api, token, display).await?;
    Ok(ok(&search_for(api, &reader, query, covers).await?))
}

pub(super) async fn search_for<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    q: String,
    covers: Option<usize>,
) -> Result<Results, Stop> {
    if q.is_empty() {
        return Ok(Results::empty(q));
    }
    let (upstream, view, is_ready) = view(api, reader).await?;
    if !is_ready {
        let books = live_search(api, reader, q.clone()).await?;
        return Ok(Results {
            top: books.first().cloned(),
            books,
            ..Results::empty(q)
        });
    }
    let (p, c, libraries, text, seen) = (
        reader.grant.id.clone(),
        reader.connection.clone(),
        upstream.libraries.clone(),
        q.clone(),
        view.clone(),
    );
    let asking = reader.clone();
    let (mut found, started) = api
        .db(move |store| {
            store.read(|db| {
                let who = Asking {
                    principal: &p,
                    connection: &c,
                    covers,
                };
                let (mut found, started) = catalog_results::<S>(db, who, &seen, &libraries, text)?;
                let gone = S::LibraryCopies::gone(db, &p)?;
                if !gone.is_empty() && may_know_of_gone::<S>(db, &asking, &seen)? {
                    add_gone::<S>(db, &p, gone, &mut found)?;
                }
                Ok((found, started))
            })
        })
        .await?;
    found.people = people_named(api, reader, &q, started, &view).await?;
    Ok(found)
}

fn add_gone<S: Services>(
    db: &rusqlite::Connection,
    principal: &str,
    gone: Vec<Gone>,
    found: &mut Results,
) -> rusqlite::Result<()> {
    let words = fold(&found.query);
    let words = words.split_whitespace().collect::<Vec<_>>();
    let matching = gone.into_iter().filter(|gone| {
        let told = fold(&format!(
            "{} {}",
            gone.title,
            gone.author.as_deref().unwrap_or_default()
        ));
        words
            .iter()
            .all(|word| told.split_whitespace().any(|part| part.starts_with(word)))
    });
    for gone in matching.take(MOST_GONE) {
        let read = S::LibraryCatalogStates::summaries(db, principal, std::slice::from_ref(&gone.book))?;
        let percent = read.get(&gone.book).map_or(0, |summary| summary.percent);
        found.books.push(ShelfBook::gone(gone, percent));
        found.suggestion = None;
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct Asking<'a> {
    principal: &'a str,
    connection: &'a str,
    covers: Option<usize>,
}

fn catalog_results<S: Services>(
    db: &rusqlite::Connection,
    who: Asking<'_>,
    view: &View,
    libraries: &[(String, String)],
    q: String,
) -> rusqlite::Result<(Results, Vec<String>)> {
    let Asking {
        principal,
        connection,
        covers,
    } = who;
    let (states, order) = S::LibraryCatalogStates::reading_states_ordered(db, principal, view.limit())?;
    let matched = S::LibraryCatalogQuery::fts_query(&q, Some("series writers"));
    let mut series = series_groups::<S>(db, connection, view, &states, matched.as_deref())?;
    series.truncate(8);
    let asked = Query {
        text: Some(q.clone()),
        sort: "title".into(),
        limit: 30,
        ..Query::default()
    };
    let mut books: Vec<ShelfBook> = S::LibraryCatalogQuery::view_books(view, db, &asked)?
        .rows
        .iter()
        .map(|b| shelf_book(b, libraries, states.get(&b.id)))
        .collect();
    add_own_facts::<S>(db, view, principal, &mut books)?;
    let mut writers = S::LibraryCatalogSearch::view_authors_matching(view, db, &q)?;
    writers.sort_by_key(|a| Reverse(a.books));
    let mut authors: Vec<AuthorRow> = writers
        .into_iter()
        .take(8)
        .map(|a| AuthorRow {
            id: a.id,
            name: a.name,
            letter: a.letter,
            sort_name: a.sort_name,
            books: Some(a.books),
            series: Some(a.series),
            cover: a.cover,
            portrait: a.portrait,
            read: 0,
            status: "unread",
            covers: None,
        })
        .collect();
    if let Some(many) = covers {
        let picker = Picker {
            db,
            view,
            principal,
            states: &states,
            many,
        };
        let shown: Vec<String> = series.iter().map(|group| group.id.clone()).collect();
        cover_series::<S>(&picker, Some(&shown), true, &mut series)?;
        let shown: Vec<String> = authors.iter().map(|author| author.id.clone()).collect();
        cover_authors::<S>(&picker, Some(&shown), &mut authors)?;
    }
    let suggestion = if books.is_empty() && series.is_empty() && authors.is_empty() && utf16::utf16_len(&q) >= 3 {
        S::LibraryCatalogSearch::nearest_spelling(&q, &S::LibraryCatalogSearch::view_names(view, db)?)
    } else {
        None
    };
    let started = S::LibraryCatalogStates::started(&states, &order);
    let results = Results {
        query: q,
        top: books.first().cloned(),
        books,
        series,
        authors,
        suggestion,
        people: Vec::new(),
    };
    Ok((results, started))
}

async fn people_named<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    q: &str,
    mut started: Vec<String>,
    view: &View,
) -> Result<Vec<PersonResult>, Stop> {
    if utf16::utf16_len(q) < 3 {
        return Ok(Vec::new());
    }
    started.truncate(STARTED);
    let mut hits = Vec::new();
    for book in &started {
        if let Ok(found) = people_in(api, reader, view, book, q).await {
            hits.extend(found);
        }
    }
    hits.sort_by_key(|h| Reverse(h.mentions));
    hits.truncate(8);
    Ok(hits)
}

async fn people_in<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    view: &View,
    book: &str,
    q: &str,
) -> Result<Vec<PersonResult>, Stop> {
    let (g, b) = (reader.grant.id.clone(), book.to_owned());
    let prepared = api
        .db(move |store| store.read(|db| Ok(S::LibraryNotes::edition_for(db, &g, &b)?)))
        .await?;
    let Some(edition) = prepared else {
        return Ok(Vec::new());
    };
    let (g, c, seen, b, text, known) = (
        reader.grant.clone(),
        reader.connection.clone(),
        view.clone(),
        book.to_owned(),
        q.to_owned(),
        edition.clone(),
    );
    let listed = api
        .db(move |store| {
            store.read(|db| {
                let Some(listed) = S::LibraryCatalogQuery::book(db, &c, &b)? else {
                    return Ok(None);
                };
                if !S::LibraryCatalogQuery::view_allows(&seen, db, &listed)? {
                    return Err(Error::Failure("book_not_found"));
                }
                if !S::AccountsReader::still_current(db, &g, &c, now())? {
                    return Err(Error::Failure("sign_in_required"));
                }
                let scope = S::AiScope::read_scope::<Ports<S>>(db, &g.id, &known, &b)?;
                Ok(Some(people_matching(&scope, &text, &b, &listed.title)))
            })
        })
        .await?;
    if let Some(found) = listed {
        return Ok(found);
    }
    let title = with_book_titled(api, reader, book).await?;
    let (g, c, b, text) = (
        reader.grant.clone(),
        reader.connection.clone(),
        book.to_owned(),
        q.to_owned(),
    );
    Ok(api
        .db(move |store| {
            store.read(|db| {
                if !S::AccountsReader::still_current(db, &g, &c, now())? {
                    return Err(Error::Failure("sign_in_required"));
                }
                let scope = S::AiScope::read_scope::<Ports<S>>(db, &g.id, &edition, &b)?;
                Ok(people_matching(&scope, &text, &b, &title))
            })
        })
        .await?)
}
