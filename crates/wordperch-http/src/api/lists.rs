//! The reader's Kavita reading lists and their own shelves with the libraries a smart shelf may name (Kotlin
//! `Library.readingLists`, `readingList` and `shelves`). Kavita keeps the lists, read with the reader's own key.

use std::collections::HashMap;
use std::sync::Arc;

use axum::http::request::Parts;
use axum::response::Response;
use serde::Serialize;
use serde_json::json;
use wordperch_accounts::{Error, reader};
use wordperch_domain::kotlin;
use wordperch_kavita::{ReadingList, ReadingListItem};
use wordperch_library::catalog::query;
use wordperch_library::catalog::states;
use wordperch_library::catalog::text::WHOLE_SERIES;
use wordperch_library::{copies, shelves};

use super::Api;
use super::account::{Stop, act, ok, token};
use super::browse::{ShelfBook, shelf_book};
use super::catalog::{Reader, Upstream, library_failed, reader, with_upstream};
use super::support::query as param;

/// Kotlin's `takeIf { it.length in 1..max }` on a query parameter.
fn bounded(parts: &Parts, name: &str, max: usize) -> Option<String> {
    param(&parts.uri, name)
        .map(std::borrow::Cow::into_owned)
        .filter(|v| (1..=max).contains(&kotlin::utf16_len(v)))
}

/// The query was one Rust can't read as Ktor does: Kotlin answers.
fn readable(parts: &Parts) -> Result<(), Stop> {
    match parts.uri.query() {
        Some(q) if q.contains('%') && percent_encoding::percent_decode_str(q).decode_utf8().is_err() => {
            Err(Stop::Forward)
        }
        _ => Ok(()),
    }
}

/// `ReadingListItem.isBook`: the same series and, for a book in a series of several, the same chapter.
pub(super) fn is_book(item: &ReadingListItem, series: &str, chapter: &str) -> bool {
    item.series_id.to_string() == series && (chapter == WHOLE_SERIES || item.chapter_id.to_string() == chapter)
}

/// The reader's lists, unpromoted first, then by title; at most 100.
async fn lists(api: &Arc<Api>, reader: &Reader, upstream: &Upstream) -> Result<Vec<ReadingList>, Stop> {
    let mut lists = match upstream.kavita.reading_lists(&upstream.key).await {
        Ok(lists) => lists,
        Err(failure) => return Err(library_failed(api, reader, failure.0).await),
    };
    lists.sort_by(|a, b| {
        a.promoted
            .cmp(&b.promoted)
            .then_with(|| kotlin::compare(&a.title.to_lowercase(), &b.title.to_lowercase()))
    });
    lists.truncate(100);
    Ok(lists)
}

async fn items(api: &Arc<Api>, reader: &Reader, upstream: &Upstream, list: i32) -> Result<Vec<ReadingListItem>, Stop> {
    match upstream
        .kavita
        .reading_list_items(&upstream.key, &list.to_string())
        .await
    {
        Ok(items) => Ok(items),
        Err(failure) => Err(library_failed(api, reader, failure.0).await),
    }
}

#[derive(Debug, Serialize)]
struct Summary {
    #[serde(serialize_with = "super::browse::provider_json")]
    id: String,
    title: String,
    count: i32,
    promoted: bool,
    has: bool,
}

/// `GET /api/v2/me/lists` and its TV twin: with `book`, whether each list holds it.
pub(super) async fn reading_lists(api: &Arc<Api>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    readable(parts)?;
    let book = bounded(parts, "book", 64);
    let token = token(api, parts, display).await?;
    let reader = reader(api, token, display).await?;
    summaries(api, &reader, book).await
}

/// `upstreamOf`: the series and book of `book`'s copy in the active library, as Kavita knows it.
pub(super) async fn upstream_of(api: &Arc<Api>, reader: &Reader, book: String) -> Result<(String, String), Stop> {
    let c = reader.connection.clone();
    let copy = api
        .db(move |store| store.read(|db| Ok(copies::of(db, &c, &book)?)))
        .await?
        .ok_or(Stop::Fail(Error::Failure("book_not_found")))?;
    Ok((copy.series, copy.chapter))
}

/// `readingLists(token, book)` once the reader is found: the reader's lists, each saying whether it holds `book`.
pub(super) async fn summaries(api: &Arc<Api>, reader: &Reader, book: Option<String>) -> Result<Response, Stop> {
    let target = match book {
        None => None,
        Some(book) => Some(upstream_of(api, reader, book).await?),
    };
    let upstream = with_upstream(api, reader).await?;
    let mut out = Vec::new();
    for list in lists(api, reader, &upstream).await? {
        let has = match &target {
            Some((series, chapter)) if list.item_count > 0 => items(api, reader, &upstream, list.id)
                .await?
                .iter()
                .any(|i| is_book(i, series, chapter)),
            _ => false,
        };
        out.push(Summary {
            id: list.id.to_string(),
            title: list.title,
            count: list.item_count,
            promoted: list.promoted,
            has,
        });
    }
    Ok(ok(&json!({ "lists": out })))
}

#[derive(Debug, Serialize)]
struct Detail {
    #[serde(serialize_with = "super::browse::provider_json")]
    id: String,
    title: String,
    books: Vec<ShelfBook>,
}

/// `GET /api/v2/me/lists/{list}` and its TV twin: the list's books in Kavita's order, as books the reader may open.
pub(super) async fn reading_list(api: &Arc<Api>, parts: &Parts, display: bool, id: String) -> Result<Response, Stop> {
    if !super::browse::provider_id(&id) {
        return Err(Stop::Reply(super::support::failure(&Error::Failure("list_not_found"))));
    }
    let token = token(api, parts, display).await?;
    let reader = reader(api, token, display).await?;
    // Kotlin reads the reader's view, then reaches Kavita again for the list.
    let view = with_upstream(api, &reader).await?;
    let upstream = with_upstream(api, &reader).await?;
    let list = lists_all(api, &reader, &upstream)
        .await?
        .into_iter()
        .find(|l| l.id.to_string() == id)
        .ok_or(Stop::Fail(Error::Failure("list_not_found")))?;
    let mut items = items(api, &reader, &upstream, list.id).await?;
    items.sort_by_key(|i| i.order);
    let (p, c, libraries, shown) = (
        reader.grant.id.clone(),
        reader.connection.clone(),
        view.libraries.clone(),
        upstream.view(&reader.connection),
    );
    let books = api
        .db(move |store| {
            store.read(|db| {
                let states = states::reading_states(db, &p, &c)?;
                let mut by_place: HashMap<(String, String), String> = HashMap::new();
                for copy in copies::all(db, &c)? {
                    by_place.insert((copy.series, copy.chapter), copy.work);
                }
                let mut works: Vec<String> = Vec::new();
                for item in &items {
                    let series = item.series_id.to_string();
                    let work = by_place
                        .get(&(series.clone(), item.chapter_id.to_string()))
                        .or_else(|| by_place.get(&(series, WHOLE_SERIES.to_owned())));
                    if let Some(work) = work
                        && !works.contains(work)
                    {
                        works.push(work.clone());
                    }
                }
                let mut books = Vec::new();
                for work in works {
                    if let Some(book) = query::book(db, &c, &work)?
                        && shown.allows(&book)
                    {
                        books.push(shelf_book(&book, &libraries, states.get(&book.id)));
                    }
                }
                Ok(books)
            })
        })
        .await?;
    Ok(ok(&Detail {
        id,
        title: list.title,
        books,
    }))
}

/// Every list Kavita gives, in its order (the detail finds its list among all, not the first 100).
async fn lists_all(api: &Arc<Api>, reader: &Reader, upstream: &Upstream) -> Result<Vec<ReadingList>, Stop> {
    match upstream.kavita.reading_lists(&upstream.key).await {
        Ok(lists) => Ok(lists),
        Err(failure) => Err(library_failed(api, reader, failure.0).await),
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ReaderShelves {
    mine: Vec<shelves::Shelf>,
    shared: Vec<shelves::Shelf>,
    max_shelves: i64,
    max_books: usize,
    libraries: Vec<serde_json::Value>,
}

/// `GET /api/v2/me/shelves` and its TV twin: the reader's shelves, then the libraries a smart shelf may name.
pub(super) async fn my_shelves(api: &Arc<Api>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    readable(parts)?;
    let book = bounded(parts, "book", 200);
    let token = token(api, parts, display).await?;
    let listed = act(api, token.clone(), display, false, move |db, g, _| {
        let connection = reader::active_connection(db)?.ok_or(Error::Failure("sign_in_required"))?;
        Ok(shelves::list(db, &g.id, &connection, book.as_deref())?)
    })
    .await?;
    let reader = reader(api, token, display).await?;
    let upstream = with_upstream(api, &reader).await?;
    let mut libraries = upstream.libraries.clone();
    libraries.sort_by(|a, b| kotlin::compare(&a.1.to_lowercase(), &b.1.to_lowercase()));
    Ok(ok(&ReaderShelves {
        mine: listed.mine,
        shared: listed.shared,
        max_shelves: shelves::MAX_SHELVES,
        max_books: shelves::MAX_BOOKS,
        libraries: libraries
            .into_iter()
            .map(|(id, name)| json!({ "id": id, "name": name }))
            .collect(),
    }))
}
