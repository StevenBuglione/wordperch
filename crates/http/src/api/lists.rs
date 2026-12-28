use std::collections::HashMap;
use std::sync::Arc;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_kavita_api::client::Client as _;
use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_library_api::catalog::states::States as _;
use wordperch_library_api::copies::Copies as _;
use wordperch_library_api::shelves::Shelves as _;

use axum::http::request::Parts;
use axum::response::Response;
use serde::Serialize;
use serde_json::json;
use wordperch_core::names::filed_title;
use wordperch_core::utf16;
use wordperch_kavita_api::catalog::{ReadingList, ReadingListItem};
use wordperch_library_api::catalog::query::View;
use wordperch_library_api::catalog::text::WHOLE_SERIES;
use wordperch_library_api::shelves;
use wordperch_store::Error;

use super::Api;
use super::account::{Stop, act, ok, token};
use super::browse::{CoverRow, ShelfBook, add_own_facts, covers_asked, shelf_book, shelf_covers, view};
use super::catalog::{Reader, Upstream, library_failed, reader, with_upstream};
use super::support::query as param;
use crate::Services;

fn bounded(parts: &Parts, name: &str, max: usize) -> Option<String> {
    param(&parts.uri, name).filter(|v| (1..=max).contains(&utf16::utf16_len(v)))
}

pub(super) fn is_book(item: &ReadingListItem, series: &str, chapter: &str) -> bool {
    item.series_id.to_string() == series && (chapter == WHOLE_SERIES || item.chapter_id.to_string() == chapter)
}

async fn lists<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    upstream: &Upstream<S::KavitaClient>,
) -> Result<Vec<ReadingList>, Stop> {
    let mut lists = match upstream.kavita.reading_lists(&upstream.key).await {
        Ok(lists) => lists,
        Err(failure) => return Err(library_failed(api, reader, failure.0).await),
    };
    lists.sort_by(|a, b| {
        a.promoted
            .cmp(&b.promoted)
            .then_with(|| filed_title(&a.title).order().cmp(&filed_title(&b.title).order()))
    });
    lists.truncate(100);
    Ok(lists)
}

async fn items<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    upstream: &Upstream<S::KavitaClient>,
    list: i32,
) -> Result<Vec<ReadingListItem>, Stop> {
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

pub(super) async fn reading_lists<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
) -> Result<Response, Stop> {
    let book = bounded(parts, "book", 64);
    let token = token(api, parts, display).await?;
    let reader = reader(api, token, display).await?;
    summaries(api, &reader, book).await
}

pub(super) async fn upstream_of<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: String,
) -> Result<(String, String), Stop> {
    let c = reader.connection.clone();
    let copy = api
        .db(move |store| store.read(|db| Ok(S::LibraryCopies::of(db, &c, &book)?)))
        .await?
        .ok_or(Stop::Fail(Error::Failure("book_not_found")))?;
    Ok((copy.series, copy.chapter))
}

pub(super) async fn summaries<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: Option<String>,
) -> Result<Response, Stop> {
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

pub(super) async fn reading_list<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    id: String,
) -> Result<Response, Stop> {
    if !super::browse::provider_id(&id) {
        return Err(Stop::Reply(super::support::failure(&Error::Failure("list_not_found"))));
    }
    let token = token(api, parts, display).await?;
    let reader = reader(api, token, display).await?;
    let seen = with_upstream(api, &reader).await?;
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
        seen.libraries.clone(),
        upstream.view(),
    );
    let books = api
        .db(move |store| store.read(|db| list_books::<S>(db, &p, &c, &items, &libraries, &shown)))
        .await?;
    Ok(ok(&Detail {
        id,
        title: list.title,
        books,
    }))
}

fn list_books<S: Services>(
    db: &rusqlite::Connection,
    principal: &str,
    connection: &str,
    items: &[ReadingListItem],
    libraries: &[(String, String)],
    shown: &View,
) -> wordperch_store::Result<Vec<ShelfBook>> {
    let states = S::LibraryCatalogStates::reading_states(db, principal, shown.limit())?;
    let mut by_place: HashMap<(String, String), String> = HashMap::new();
    for copy in S::LibraryCopies::all(db, connection)? {
        by_place.insert((copy.series, copy.chapter), copy.work);
    }
    let mut works: Vec<String> = Vec::new();
    for item in items {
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
        if let Some(book) = S::LibraryCatalogQuery::book(db, connection, &work)?
            && S::LibraryCatalogQuery::view_allows(shown, db, &book)?
        {
            books.push(shelf_book(&book, libraries, states.get(&book.id)));
        }
    }
    add_own_facts::<S>(db, shown, principal, &mut books)?;
    Ok(books)
}

async fn lists_all<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    upstream: &Upstream<S::KavitaClient>,
) -> Result<Vec<ReadingList>, Stop> {
    match upstream.kavita.reading_lists(&upstream.key).await {
        Ok(lists) => Ok(lists),
        Err(failure) => Err(library_failed(api, reader, failure.0).await),
    }
}

#[derive(Debug, Serialize)]
struct ShelfRow {
    #[serde(flatten)]
    shelf: shelves::Shelf,
    #[serde(skip_serializing_if = "Option::is_none")]
    covers: Option<Vec<CoverRow>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ReaderShelves {
    mine: Vec<ShelfRow>,
    shared: Vec<ShelfRow>,
    max_shelves: i64,
    max_books: usize,
    libraries: Vec<serde_json::Value>,
}

async fn covered<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    listed: &shelves::Listed,
    many: usize,
) -> Result<HashMap<String, Vec<CoverRow>>, Stop> {
    let (_, seen, is_ready) = view(api, reader).await?;
    if !is_ready {
        return Ok(HashMap::new());
    }
    let ids: Vec<String> = listed
        .mine
        .iter()
        .chain(&listed.shared)
        .map(|shelf| shelf.id.clone())
        .collect();
    let reader = reader.clone();
    Ok(api
        .db(move |store| store.read(|db| shelf_covers::<S>(db, &reader, &seen, &ids, many)))
        .await?)
}

pub(super) async fn my_shelves<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    let book = bounded(parts, "book", 200);
    let asked = covers_asked(&parts.uri)?;
    let token = token(api, parts, display).await?;
    let listed = act(api, token.clone(), display, false, move |db, g, now| {
        let connection = S::AccountsReader::first_source(db, g, now)?;
        Ok(S::LibraryShelves::list(db, &g.id, &connection, book.as_deref())?)
    })
    .await?;
    let reader = reader(api, token, display).await?;
    let upstream = super::catalog::combined(api, &reader).await?;
    let mut libraries = upstream.libraries.clone();
    libraries.sort_by_cached_key(|(_, name)| (filed_title(name).sortable(), name.clone()));
    let mut covers = match asked {
        Some(many) => covered(api, &reader, &listed, many).await?,
        None => HashMap::new(),
    };
    let mut row = |shelf: shelves::Shelf| ShelfRow {
        covers: covers.remove(&shelf.id),
        shelf,
    };
    Ok(ok(&ReaderShelves {
        mine: listed.mine.into_iter().map(&mut row).collect(),
        shared: listed.shared.into_iter().map(&mut row).collect(),
        max_shelves: shelves::MAX_SHELVES,
        max_books: shelves::MAX_BOOKS,
        libraries: libraries
            .into_iter()
            .map(|(id, name)| json!({ "id": id, "name": name }))
            .collect(),
    }))
}
