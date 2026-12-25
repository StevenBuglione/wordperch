use wordperch_kavita_api::client::Client as _;
use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_library_api::catalog::states::States as _;
use wordperch_library_api::first_published::FirstPublished as _;
use wordperch_reading_api::account::Account as _;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use wordperch_core::numeric::Saturate;

use axum::http::request::Parts;
use rusqlite::Connection;
use serde::Serialize;
use serde_json::json;
use wordperch_contract::types::SeriesSummaryOf;
use wordperch_library_api::catalog::query::{Grouping, Query, View};
use wordperch_library_api::catalog::states::BookState;
use wordperch_store::{Error, now};

use super::super::Api;
use super::super::account::{Stop, early, ok, token};
use super::super::catalog::{Reader, Upstream, reader};
use super::covers::{CoverRow, Picker, covers_asked};
use super::rank::{first_max, in_series_order, most};
use super::{ShelfBook, add_own_facts, detail_reader, detail_view, provider_json, provider_json_opt, shelf_book, view};
use crate::Services;

pub(in crate::api) fn missing(owned: &[Option<f64>], expected: Option<i32>) -> Vec<i64> {
    let numbers: Vec<f64> = owned
        .iter()
        .flatten()
        .copied()
        .filter(|n| n.is_finite() && *n >= 0.0)
        .collect();
    let wholes: HashSet<i64> = numbers
        .iter()
        .filter(|n| *n % 1.0 == 0.0 && **n >= 1.0)
        .map(|n| Saturate::<i32>::saturate(*n))
        .map(i64::from)
        .collect();
    let highest = numbers
        .iter()
        .copied()
        .reduce(f64::max)
        .map_or(0, |n| i64::from(Saturate::<i32>::saturate(n)));
    if highest > 1000 {
        return Vec::new();
    }
    let last = highest.max(expected.filter(|e| (1..=1000).contains(e)).map_or(0, i64::from));
    if last == 0 || numbers.is_empty() {
        return Vec::new();
    }
    let gaps: Vec<i64> = (1..=last).filter(|n| !wholes.contains(n)).collect();
    if gaps.len() > 100 { Vec::new() } else { gaps }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::api) struct SeriesGroup {
    #[serde(serialize_with = "provider_json")]
    pub(in crate::api) id: String,
    pub(in crate::api) name: String,
    pub(in crate::api) letter: char,
    pub(in crate::api) books: Option<i64>,
    pub(in crate::api) author: Option<String>,
    pub(in crate::api) cover: Option<String>,
    pub(in crate::api) first_year: Option<i32>,
    pub(in crate::api) last_year: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(in crate::api) published_from: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(in crate::api) published_to: Option<i32>,
    pub(in crate::api) read: i64,
    pub(in crate::api) status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(in crate::api) missing: Option<Vec<i64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(in crate::api) covers: Option<Vec<CoverRow>>,
}

pub(in crate::api) fn series_groups<S: Services>(
    db: &Connection,
    connection: &str,
    view: &View,
    states: &HashMap<String, BookState>,
    matched: Option<&str>,
) -> rusqlite::Result<Vec<SeriesGroup>> {
    let ids: Vec<String> = states.keys().cloned().collect();
    let of = S::LibraryCatalogQuery::series_of(view, db, connection, &ids)?;
    let published = S::LibraryFirstPublished::series_published(view, db)?;
    Ok(S::LibraryCatalogQuery::view_series(view, db, matched)?
        .into_iter()
        .map(|s| {
            let mine: Vec<(&String, &BookState)> = of
                .iter()
                .filter(|(_, series)| *series == s.id)
                .filter_map(|(book, _)| states.get(book).map(|state| (book, state)))
                .collect();
            let read = i64::try_from(mine.iter().filter(|(_, st)| st.status == "finished").count()).unwrap_or(0);
            let current = first_max(mine.iter().filter(|(_, st)| st.status == "reading"), |(_, st)| {
                st.recency
            });
            let label = if read >= s.books {
                "finished"
            } else if current.is_some() || read > 0 {
                "reading"
            } else {
                "unread"
            };
            let published = published.get(&s.id);
            SeriesGroup {
                published_from: published.map(|(from, _)| *from),
                published_to: published.map(|(_, to)| *to),
                id: s.id,
                name: s.name,
                letter: s.letter,
                books: Some(s.books),
                author: s.author,
                cover: current.map(|(book, _)| (*book).clone()).or(s.first_book),
                first_year: s.first_year,
                last_year: s.last_year,
                read,
                status: label,
                missing: None,
                covers: None,
            }
        })
        .collect())
}

pub(in crate::api) fn cover_series<S: Services>(
    picker: &Picker<'_>,
    only: Option<&[String]>,
    hide_missing: bool,
    series: &mut [SeriesGroup],
) -> rusqlite::Result<()> {
    let mut shown = picker.groups::<S>(Grouping::Series, only, hide_missing)?;
    for group in series {
        let Some(found) = shown.remove(&group.id) else { continue };
        group.covers = found.covers;
        group.missing = found.missing;
    }
    Ok(())
}

fn hides_missing<S: Services>(db: &Connection, principal: &str) -> wordperch_store::Result<bool> {
    Ok(S::ReadingAccount::preferences(db, principal)?
        .values
        .get("library.missingVolumes")
        .is_some_and(|v| v == "hide"))
}

pub(in crate::api) async fn series<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
) -> Result<axum::response::Response, Stop> {
    let token = early(token(api, parts, display).await)?;
    let covers = covers_asked(&parts.uri)?;
    let reader = reader(api, token, display).await?;
    let series = series_list(api, &reader, covers).await?;
    Ok(ok(&json!({ "series": series })))
}

pub(in crate::api) async fn series_list<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    covers: Option<usize>,
) -> Result<Vec<SeriesGroup>, Stop> {
    let (_, view, is_ready) = view(api, reader).await?;
    if !is_ready {
        return super::live::series(api, reader).await;
    }
    let (p, c) = (reader.grant.id.clone(), reader.connection.clone());
    let series = api
        .db(move |store| {
            store.read(|db| {
                let states = S::LibraryCatalogStates::reading_states(db, &p, &c)?;
                let mut series = series_groups::<S>(db, &c, &view, &states, None)?;
                if let Some(many) = covers {
                    let picker = Picker {
                        db,
                        view: &view,
                        principal: &p,
                        states: &states,
                        many,
                    };
                    cover_series::<S>(&picker, None, hides_missing::<S>(db, &p)?, &mut series)?;
                }
                Ok(series)
            })
        })
        .await?;
    Ok(series)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::api) struct SeriesDetail {
    #[serde(serialize_with = "provider_json")]
    pub(in crate::api) id: String,
    pub(in crate::api) name: String,
    pub(in crate::api) author: Option<String>,
    #[serde(serialize_with = "provider_json_opt")]
    pub(in crate::api) author_id: Option<String>,
    pub(in crate::api) books: Vec<ShelfBook>,
    pub(in crate::api) summary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(in crate::api) summary_of: Option<SeriesSummaryOf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(in crate::api) summary_book: Option<String>,
    pub(in crate::api) genres: Vec<String>,
    pub(in crate::api) first_year: Option<i32>,
    pub(in crate::api) last_year: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(in crate::api) published_from: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(in crate::api) published_to: Option<i32>,
    pub(in crate::api) next: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(in crate::api) next_summary: Option<String>,
    pub(in crate::api) read: i64,
    pub(in crate::api) missing: Vec<i64>,
}

pub(in crate::api) async fn series_detail<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    id: String,
) -> Result<axum::response::Response, Stop> {
    let (reader, upstream, view) = detail_reader(api, parts, display, &id, "series_not_found").await?;
    Ok(ok(&series_of(api, &reader, upstream, view, id).await?))
}

pub(in crate::api) async fn app_series<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    id: String,
) -> Result<SeriesDetail, Stop> {
    let (upstream, view) = detail_view(api, reader).await?;
    series_of(api, reader, upstream, view, id).await
}

pub(super) async fn series_of<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    upstream: Upstream<S::KavitaClient>,
    view: View,
    id: String,
) -> Result<SeriesDetail, Stop> {
    let (p, c, libraries, i) = (
        reader.grant.id.clone(),
        reader.connection.clone(),
        upstream.libraries.clone(),
        id.clone(),
    );
    let (mut detail, hide, described) = api
        .db(move |store| store.read(|db| series_page::<S>(db, &p, &c, &view, &libraries, &i)))
        .await?;
    let (total, own) = own_facts(api, reader, &upstream, &id).await?;
    if !hide {
        let owned: Vec<Option<f64>> = detail.books.iter().map(|b| b.number.map(|n| n.0)).collect();
        detail.missing = missing(&owned, total);
    }
    if let Some(own) = own.filter(|own| !described.contains(own)) {
        detail.summary = Some(own);
        detail.summary_of = Some(SeriesSummaryOf::Series);
        detail.summary_book = None;
    }
    Ok(detail)
}

pub(super) fn series_page<S: Services>(
    db: &Connection,
    principal: &str,
    connection: &str,
    view: &View,
    libraries: &[(String, String)],
    id: &str,
) -> wordperch_store::Result<(SeriesDetail, bool, Vec<String>)> {
    let states = S::LibraryCatalogStates::reading_states(db, principal, connection)?;
    let hide = hides_missing::<S>(db, principal)?;
    let found = S::LibraryCatalogQuery::view_books(
        view,
        db,
        &Query {
            series: Some(id.to_owned()),
            sort: "series".into(),
            limit: 500,
            ..Query::default()
        },
    )?;
    let rows = in_series_order(found.rows);
    let Some(first) = rows.first() else {
        return Err(Error::Failure("series_not_found"));
    };
    let mut books: Vec<ShelfBook> = rows
        .iter()
        .map(|b| shelf_book(b, libraries, states.get(&b.id)))
        .collect();
    add_own_facts::<S>(db, principal, &mut books)?;
    let author = most(rows.iter().flat_map(|b| b.writers.iter().cloned()));
    let next = first_max(books.iter().filter(|b| b.status == "reading"), |b| {
        states.get(&b.id).map_or(0, |s| s.recency)
    })
    .or_else(|| books.iter().find(|b| b.status != "finished"))
    .map(|b| b.id.clone());
    let mut genres: Vec<String> = Vec::new();
    for genre in rows.iter().flat_map(|b| b.genres.iter()) {
        if !genres.contains(genre) {
            genres.push(genre.clone());
        }
    }
    genres.truncate(5);
    let published: Option<Vec<i32>> = books.iter().map(|book| book.first_published).collect();
    let described = rows.iter().find(|b| b.summary.is_some());
    let next_summary = rows
        .iter()
        .find(|b| Some(&b.id) == next.as_ref())
        .and_then(|b| b.summary.clone());
    let detail = SeriesDetail {
        published_from: published.iter().flatten().min().copied(),
        published_to: published.iter().flatten().max().copied(),
        id: id.to_owned(),
        name: first.series_name.clone().unwrap_or_else(|| first.title.clone()),
        author: author.as_ref().map(|(_, name)| name.clone()),
        author_id: author.map(|(id, _)| id),
        summary: described.and_then(|b| b.summary.clone()),
        summary_of: described.map(|_| SeriesSummaryOf::Book),
        summary_book: described.map(|b| b.id.clone()),
        genres,
        first_year: rows.iter().filter_map(|b| b.year).min(),
        last_year: rows.iter().filter_map(|b| b.year).max(),
        next,
        next_summary,
        read: i64::try_from(books.iter().filter(|b| b.status == "finished").count()).unwrap_or(0),
        books,
        missing: Vec::new(),
    };
    let every = rows.into_iter().filter_map(|b| b.summary).collect();
    Ok((detail, hide, every))
}

async fn own_facts<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    upstream: &Upstream<S::KavitaClient>,
    id: &str,
) -> Result<(Option<i32>, Option<String>), Stop> {
    let now = now();
    let (i, c) = (id.to_owned(), reader.connection.clone());
    let known = api
        .db(move |store| store.read(|db| Ok(S::LibraryCatalogQuery::series_total(db, &c, &i, now)?)))
        .await?;
    let Some(known) = known else { return Ok((None, None)) };
    if known.fresh || known.connection != upstream.source.connection {
        return Ok((known.total, known.summary));
    }
    let read = tokio::time::timeout(
        std::time::Duration::from_millis(2500),
        upstream.kavita.metadata(&upstream.key, &known.upstream),
    )
    .await;
    let Ok(Ok(found)) = read else {
        return Ok((known.total, known.summary));
    };
    let (c, i) = (reader.connection.clone(), id.to_owned());
    let kept = api
        .db(move |store| {
            store.write(|tx| {
                S::LibraryCatalogQuery::keep_series_total(
                    tx,
                    &known.connection,
                    &known.upstream,
                    found.total_count,
                    found.summary.as_deref(),
                    now,
                )?;
                Ok(S::LibraryCatalogQuery::series_total(tx, &c, &i, now)?)
            })
        })
        .await?;
    Ok(kept.map_or((None, None), |kept| (kept.total, kept.summary)))
}
