use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_library_api::catalog::states::States as _;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use axum::http::request::Parts;
use rusqlite::Connection;
use serde::Serialize;
use serde_json::json;
use wordperch_library_api::catalog::query::{Author, Grouping, Query, View};
use wordperch_sources_api::ENGLISH;
use wordperch_store::Error;

use super::super::Api;
use super::super::account::{Stop, early, ok, token};
use super::super::catalog::{Reader, Upstream, reader};
use super::super::people::{Known, known, read_in};
use super::covers::{CoverRow, Picker, covers_asked};
use super::{ShelfBook, add_own_facts, detail_reader, detail_view, provider_json, shelf_book, view};
use crate::Services;

#[derive(Debug, Serialize)]
pub(in crate::api) struct AuthorRow {
    #[serde(serialize_with = "provider_json")]
    pub(in crate::api) id: String,
    pub(in crate::api) name: String,
    pub(in crate::api) letter: char,
    #[serde(rename = "sortName", skip_serializing_if = "Option::is_none")]
    pub(in crate::api) sort_name: Option<String>,
    pub(in crate::api) books: Option<i64>,
    pub(in crate::api) series: Option<i64>,
    pub(in crate::api) cover: Option<String>,
    pub(in crate::api) read: i64,
    pub(in crate::api) status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(in crate::api) covers: Option<Vec<CoverRow>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(in crate::api) portrait: Option<String>,
}

pub(in crate::api) async fn authors<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
) -> Result<axum::response::Response, Stop> {
    let token = early(token(api, parts, display).await)?;
    let covers = covers_asked(&parts.uri)?;
    let reader = reader(api, token, display).await?;
    let authors = author_list(api, &reader, covers).await?;
    Ok(ok(&json!({ "authors": authors })))
}

pub(in crate::api) async fn author_list<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    covers: Option<usize>,
) -> Result<Vec<AuthorRow>, Stop> {
    let (_, view, is_ready) = view(api, reader).await?;
    if !is_ready {
        return super::live::authors(api, reader).await;
    }
    let (p, c) = (reader.grant.id.clone(), reader.connection.clone());
    let authors = api
        .db(move |store| store.read(|db| author_rows::<S>(db, &view, &p, &c, covers)))
        .await?;
    Ok(authors)
}

fn author_rows<S: Services>(
    db: &Connection,
    view: &View,
    principal: &str,
    connection: &str,
    covers: Option<usize>,
) -> wordperch_store::Result<Vec<AuthorRow>> {
    let states = S::LibraryCatalogStates::reading_states(db, principal, connection)?;
    let ids: Vec<String> = states.keys().cloned().collect();
    let mut read: HashMap<String, i64> = HashMap::new();
    let mut reading: HashSet<String> = HashSet::new();
    for (book, people) in S::LibraryCatalogQuery::writers_of(view, db, &ids)? {
        let Some(state) = states.get(&book) else { continue };
        tally(state.status, people, &mut read, &mut reading);
    }
    let mut authors: Vec<AuthorRow> = S::LibraryCatalogQuery::view_authors(view, db)?
        .into_iter()
        .map(|a| author_row(a, &read, &reading))
        .collect();
    if let Some(many) = covers {
        let picker = Picker {
            db,
            view,
            principal,
            states: &states,
            many,
        };
        cover_authors::<S>(&picker, None, &mut authors)?;
    }
    Ok(authors)
}

pub(in crate::api) fn cover_authors<S: Services>(
    picker: &Picker<'_>,
    only: Option<&[String]>,
    authors: &mut [AuthorRow],
) -> rusqlite::Result<()> {
    let mut shown = picker.groups::<S>(Grouping::Author, only, true)?;
    for author in authors {
        author.covers = shown.remove(&author.id).and_then(|shown| shown.covers);
    }
    Ok(())
}

fn tally(status: &str, people: Vec<String>, read: &mut HashMap<String, i64>, reading: &mut HashSet<String>) {
    for person in people {
        match status {
            "finished" => *read.entry(person).or_default() += 1,
            "reading" => {
                reading.insert(person);
            }
            _ => {}
        }
    }
}

fn author_row(a: Author, read: &HashMap<String, i64>, reading: &HashSet<String>) -> AuthorRow {
    let done = read.get(&a.id).copied().unwrap_or(0);
    let label = if (1..=done).contains(&a.books) {
        "finished"
    } else if reading.contains(&a.id) || done > 0 {
        "reading"
    } else {
        "unread"
    };
    AuthorRow {
        id: a.id,
        name: a.name,
        letter: a.letter,
        sort_name: a.sort_name,
        books: Some(a.books),
        series: Some(a.series),
        cover: a.cover,
        read: done,
        status: label,
        covers: None,
        portrait: a.portrait,
    }
}

#[derive(Debug, Serialize)]
pub(in crate::api) struct AuthorDetail {
    #[serde(serialize_with = "provider_json")]
    pub(in crate::api) id: String,
    pub(in crate::api) name: String,
    pub(in crate::api) books: Vec<ShelfBook>,
    pub(in crate::api) read: i64,
    pub(in crate::api) reading: i64,
    pub(in crate::api) series: i64,
    #[serde(flatten)]
    pub(in crate::api) known: Known,
}

pub(in crate::api) async fn author_detail<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    id: String,
) -> Result<axum::response::Response, Stop> {
    let (reader, upstream, view) = detail_reader(api, parts, display, &id, "author_not_found").await?;
    let language = read_in(parts);
    let author = author_of(api, &reader, &upstream, view, (id, language)).await?;
    api.people.opened.add(&reader.connection, &author.id, language);
    Ok(ok(&author))
}

pub(in crate::api) async fn app_author<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    id: String,
) -> Result<AuthorDetail, Stop> {
    let (upstream, view) = detail_view(api, reader).await?;
    author_of(api, reader, &upstream, view, (id, ENGLISH)).await
}

pub(super) async fn author_of<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    upstream: &Upstream<S::KavitaClient>,
    view: View,
    (id, language): (String, &'static str),
) -> Result<AuthorDetail, Stop> {
    let (p, c, libraries) = (
        reader.grant.id.clone(),
        reader.connection.clone(),
        upstream.libraries.clone(),
    );
    let detail = api
        .db(move |store| {
            store.read(|db| {
                let states = S::LibraryCatalogStates::reading_states(db, &p, &c)?;
                let known = known::<S>(db, &c, &id, language)?.with_facts::<S>(db, &c, &id)?;
                let query = Query {
                    author: Some(id.clone()),
                    sort: "author-page".into(),
                    limit: 1000,
                    ..Query::default()
                };
                let rows = S::LibraryCatalogQuery::view_books(&view, db, &query)?.rows;
                let Some(first) = rows.first().cloned() else {
                    return Err(Error::Failure("author_not_found"));
                };
                let mut books: Vec<ShelfBook> = rows
                    .iter()
                    .map(|b| shelf_book(b, &libraries, states.get(&b.id)))
                    .collect();
                add_own_facts::<S>(db, &p, &mut books)?;
                let name = first
                    .writers
                    .iter()
                    .find(|(w, _)| *w == id)
                    .map_or_else(|| first.author().unwrap_or_default().to_owned(), |(_, n)| n.clone());
                let distinct: HashSet<&String> = rows
                    .iter()
                    .filter(|r| r.series_books > 1)
                    .map(|r| &r.upstream_series)
                    .collect();
                let count =
                    |status: &str| i64::try_from(books.iter().filter(|b| b.status == status).count()).unwrap_or(0);
                Ok(AuthorDetail {
                    id,
                    name,
                    read: count("finished"),
                    reading: count("reading"),
                    series: i64::try_from(distinct.len()).unwrap_or(0),
                    books,
                    known,
                })
            })
        })
        .await?;
    Ok(detail)
}
