//! `GET /api/v2/search` and its TV twin (Kotlin `CatalogRoutes.kt`, `DisplayRoutes.kt` and `Library.searchFor`):
//! the books, series and writers of the reader's catalogue that match, the nearest spelling when nothing does, and
//! the people and places met so far in the books they have started.
//!
//! Before the reader's catalogue is ready, the books are Kavita's own search (M10 slice 4). Each started book's people
//! are read as Kotlin reads them: from its catalogue entry and the reader's edition, else through the library, which
//! may prepare the book first. A book that fails there adds no one, as Kotlin's `runCatching` leaves it out.

use std::cmp::Reverse;
use std::sync::Arc;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::Response;
use serde::Serialize;
use wordperch_accounts::{Error, now, reader as accounts};
use wordperch_domain::intelligence::xray::{PersonResult, people_matching};
use wordperch_domain::kotlin;
use wordperch_intelligence::assistant as intelligence;
use wordperch_library::catalog::query::{self, Query, View, fts_query};
use wordperch_library::catalog::{search, states};

use super::Api;
use super::account::{Stop, early, ok, token};
use super::book::{lent, with_book, with_book_titled};
use super::browse::{AuthorRow, SeriesGroup, ShelfBook, live_search, series_groups, shelf_book, view};
use super::catalog::{Reader, reader};
use super::support::{error, failure, query as param};

/// The longest search, in UTF-16 units.
const MAX_QUERY: usize = 100;
/// How many of the reader's started books are searched for people.
const STARTED: usize = 6;

/// `SearchResults`, every field written.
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

/// `GET /api/v2/search` and `GET /api/v2/display/search`: the library served and a TV's cookie, then the query
/// (a reader's too long one is `invalid_catalog_query`, a TV's `invalid_catalog_cursor`), then the search.
pub(super) async fn search(api: &Arc<Api>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    let raw = parts.uri.query().unwrap_or_default();
    if super::support::undecodable(raw) {
        return Err(Stop::Forward);
    }
    let token = early(token(api, parts, display).await)?;
    let query = kotlin::trim(&param(&parts.uri, "query").unwrap_or_default()).to_owned();
    if kotlin::utf16_len(&query) > MAX_QUERY {
        return Err(Stop::Reply(if display {
            failure(&Error::Failure("invalid_catalog_cursor"))
        } else {
            error(StatusCode::UNPROCESSABLE_ENTITY, "invalid_catalog_query")
        }));
    }
    let reader = reader(api, token, display).await?;
    Ok(ok(&search_for(api, &reader, query).await?))
}

/// `searchFor`: books, series and writers from the catalogue, the best book first, and the people met so far. A
/// reading app's search ([`super::browse::app_search`]) reads it all too, as Kotlin's does, and keeps the books.
pub(super) async fn search_for(api: &Arc<Api>, reader: &Reader, q: String) -> Result<Results, Stop> {
    if q.is_empty() {
        return Ok(Results::empty(q));
    }
    let (upstream, view, is_ready) = view(api, reader).await?;
    if !is_ready {
        // Before the first sync, Kavita's own search: its books, the first one on top.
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
    let (mut found, started) = api
        .db(move |store| store.read(|db| Ok(catalog_results(db, &p, &c, &seen, &libraries, text)?)))
        .await?;
    found.people = people_named(api, reader, &q, started, &view).await?;
    Ok(found)
}

/// The catalogue's part of a search, read in one go (#77), with the books the reader has started.
fn catalog_results(
    db: &rusqlite::Connection,
    principal: &str,
    connection: &str,
    view: &View,
    libraries: &[(String, String)],
    q: String,
) -> rusqlite::Result<(Results, Vec<String>)> {
    let (states, order) = states::reading_states_ordered(db, principal, connection)?;
    let matched = fts_query(&q, Some("series writers"));
    let mut series = series_groups(db, connection, view, &states, matched.as_deref())?;
    series.truncate(8);
    let asked = Query {
        text: Some(q.clone()),
        sort: "title".into(),
        limit: 30,
        ..Query::default()
    };
    let books: Vec<ShelfBook> = view
        .books(db, &asked)?
        .rows
        .iter()
        .map(|b| shelf_book(b, libraries, states.get(&b.id)))
        .collect();
    let mut writers = view.authors_matching(db, &q)?;
    writers.sort_by_key(|a| Reverse(a.books));
    let authors: Vec<AuthorRow> = writers
        .into_iter()
        .take(8)
        .map(|a| AuthorRow {
            id: a.id,
            name: a.name,
            books: Some(a.books),
            series: Some(a.series),
            cover: a.cover,
            read: 0,
            status: "unread",
        })
        .collect();
    // Nothing matched: offer the nearest spelling among what this reader can see.
    let suggestion = if books.is_empty() && series.is_empty() && authors.is_empty() && kotlin::utf16_len(&q) >= 3 {
        search::nearest_spelling(&q, &view.names(db)?)
    } else {
        None
    };
    let started = states::started(&states, &order);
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

/// `peopleNamed`: people and places whose names hold `q`, from the first six books the reader has started, each
/// counted only up to where they are in that book; the most mentioned eight. A book lent to the reader is
/// Kotlin's to read, so the whole search goes to Kotlin before any book is read.
async fn people_named(
    api: &Arc<Api>,
    reader: &Reader,
    q: &str,
    mut started: Vec<String>,
    view: &View,
) -> Result<Vec<PersonResult>, Stop> {
    if kotlin::utf16_len(q) < 3 {
        return Ok(Vec::new());
    }
    started.truncate(STARTED);
    let (p, books) = (reader.grant.id.clone(), started.clone());
    let borrowed = api
        .db(move |store| {
            store.read(|db| {
                for book in &books {
                    if lent(db, &p, book)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            })
        })
        .await?;
    if borrowed {
        return Err(Stop::Forward);
    }
    let mut hits = Vec::new();
    for book in &started {
        match people_in(api, reader, view, book, q).await {
            Ok(found) => hits.extend(found),
            Err(Stop::Forward) => return Err(Stop::Forward),
            Err(_) => {}
        }
    }
    hits.sort_by_key(|h| Reverse(h.mentions));
    hits.truncate(8);
    Ok(hits)
}

/// One started book's people that match: from the catalogue and the reader's edition when it lists the book and
/// they have one (`catalogScope`), else through the library, preparing the book if need be (`readScope`).
async fn people_in(
    api: &Arc<Api>,
    reader: &Reader,
    view: &View,
    book: &str,
    q: &str,
) -> Result<Vec<PersonResult>, Stop> {
    let (g, c, seen, b, text) = (
        reader.grant.clone(),
        reader.connection.clone(),
        view.clone(),
        book.to_owned(),
        q.to_owned(),
    );
    let listed = api
        .db(move |store| {
            store.read(|db| {
                let Some(listed) = query::book(db, &c, &b)? else {
                    return Ok(None);
                };
                if !seen.allows(&listed) {
                    return Err(Error::Failure("book_not_found"));
                }
                let Some(edition) = wordperch_library::notes::edition_for(db, &g.id, &b)? else {
                    return Ok(None);
                };
                if !accounts::still_current(db, &g, &c, now())? {
                    return Err(Error::Failure("sign_in_required"));
                }
                let scope = intelligence::read_scope(db, &g.id, &edition, &b)?;
                Ok(Some(people_matching(&scope, &text, &b, &listed.title)))
            })
        })
        .await?;
    if let Some(found) = listed {
        return Ok(found);
    }
    let title = with_book_titled(api, reader, book).await?;
    with_book(api, reader, book).await?;
    let edition = super::books::edition(api, reader, book).await?;
    let (g, c, b, text) = (
        reader.grant.clone(),
        reader.connection.clone(),
        book.to_owned(),
        q.to_owned(),
    );
    Ok(api
        .db(move |store| {
            store.read(|db| {
                if !accounts::still_current(db, &g, &c, now())? {
                    return Err(Error::Failure("sign_in_required"));
                }
                let scope = intelligence::read_scope(db, &g.id, &edition, &b)?;
                Ok(people_matching(&scope, &text, &b, &title))
            })
        })
        .await?)
}
