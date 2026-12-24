mod authors;
mod covers;
mod cursor;
mod facts;
mod genres;
mod live;
pub(super) mod own;
mod rank;
mod series;
mod shelf;

pub(super) use live::writers_of as live_writers;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_library_api::catalog::states::States as _;
use wordperch_library_api::catalog::sync::Sync as _;
use wordperch_library_api::shelves::Shelves as _;

use std::sync::Arc;

use axum::http::StatusCode;
use axum::http::request::Parts;
use serde::Serialize;
use serde_json::json;
use wordperch_core::utf16;
use wordperch_library_api::catalog::query::{Book, Query, View};
use wordperch_library_api::catalog::states::BookState;
use wordperch_library_api::home::cinema::Writer;
use wordperch_library_api::shelves;
use wordperch_library_api::shelves::JavaDouble;
use wordperch_library_provider_api::AgeLimit;
use wordperch_store::{Error, now};

use super::Api;
use super::account::{Stop, early, ok, token};
use super::catalog::{FirstSync, Reader, Upstream, arriving, combined, reader};
use super::support::{error, query as param};
use crate::Services;
pub(super) use authors::{AuthorRow, app_author, author_detail, author_list, authors, cover_authors};
pub(super) use covers::{CoverRow, Picker, covers_asked, shelf_covers};
pub(super) use cursor::MAX_CURSOR;
use cursor::{CURSOR_SECONDS, MAX_ID, context, decode, encode, int_long, url_decoder};
pub(super) use facts::add_own_facts;
pub(super) use genres::genres;
pub(super) use series::{
    SeriesGroup, app_series, cover_series, missing, series, series_detail, series_groups, series_list,
};
use shelf::{Lists, Owner, Shelf, Shelving, rules_query, shelf_page, split};

pub(super) fn provider_json<S: serde::Serializer>(id: &str, out: S) -> Result<S::Ok, S::Error> {
    Serialize::serialize(&wordperch_accounts_api::permissions::provider_id(id), out)
}

#[expect(clippy::ref_option, reason = "serde's serialize_with passes the field by reference")]
pub(super) fn provider_json_opt<S: serde::Serializer>(id: &Option<String>, out: S) -> Result<S::Ok, S::Error> {
    match id {
        Some(id) => provider_json(id, out),
        None => out.serialize_none(),
    }
}

pub(super) fn provider_id(value: &str) -> bool {
    !value.is_empty() && utf16::utf16_len(value) <= MAX_ID && !value.chars().any(utf16::is_iso_control)
}

#[derive(Debug, Clone)]
pub(super) struct Ask {
    query: String,
    author: Option<String>,
    series: Option<String>,
    status: String,
    sort: String,
    shelf: Option<String>,
    wpm: Option<i64>,
    genre: Option<String>,
    minutes: Minutes,
}

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Minutes {
    least: Option<i64>,
    most: Option<i64>,
}

fn int(text: &str) -> Option<i64> {
    wordperch_core::java::number::to_int_or_null(text).map(i64::from)
}

fn shelf_ask(parts: &Parts) -> Option<Ask> {
    let uri = &parts.uri;
    let get = |name: &str| param(uri, name);
    let query = utf16::trim(&get("query").unwrap_or_default()).to_owned();
    let id = |name: &str| match get(name) {
        None => Ok(None),
        Some(v) if provider_id(&v) => Ok(Some(v)),
        Some(_) => Err(()),
    };
    let (Ok(author), Ok(series)) = (id("author"), id("series")) else {
        return None;
    };
    let status = get("status").unwrap_or_else(|| "all".into());
    let shelf = match get("shelf") {
        None => None,
        Some(id) => {
            let units: Vec<u16> = id.encode_utf16().collect();
            let fits = (8..=64).contains(&units.len())
                && units
                    .iter()
                    .all(|&u| utf16::unit_is_letter_or_digit(u) || u == u16::from(b'-') || u == u16::from(b'_'));
            if !fits {
                return None;
            }
            Some(id)
        }
    };
    let wpm = match get("wpm") {
        None => None,
        Some(w) => Some(int(&w).filter(|w| (60..=2400).contains(w))?),
    };
    let minutes = |name: &str| match get(name) {
        None => Some(None),
        Some(value) => int(&value)
            .filter(|minutes| (1..=MOST_MINUTES).contains(minutes))
            .map(Some),
    };
    let genre = match get("genre") {
        None => None,
        Some(name) => Some(Some(name).filter(|name| !utf16::is_blank(name) && utf16::utf16_len(name) <= 100)?),
    };
    let sorts: &[&str] = if shelf.is_some() {
        &["added", "title", "author", "shelf", "opened", "length"]
    } else {
        &["added", "title", "author", "opened", "length"]
    };
    let sort = get("sort").unwrap_or_else(|| if shelf.is_some() { "shelf" } else { "added" }.into());
    if utf16::utf16_len(&query) > 100
        || !["all", "reading", "unread", "finished"].contains(&status.as_str())
        || !sorts.contains(&sort.as_str())
    {
        return None;
    }
    Some(Ask {
        query,
        author,
        series,
        status,
        sort,
        shelf,
        wpm,
        genre,
        minutes: Minutes {
            least: minutes("minMinutes")?,
            most: minutes("maxMinutes")?,
        },
    })
}

const MOST_MINUTES: i64 = 600_000;

impl Ask {
    fn needs_the_catalog(&self) -> bool {
        let Minutes { least, most } = self.minutes;
        self.genre.is_some() || least.is_some() || most.is_some() || matches!(self.sort.as_str(), "opened" | "length")
    }

    fn scope(&self, bound: &str, source: &str) -> String {
        let or_null = |v: &Option<String>| v.clone().unwrap_or_else(|| "null".into());
        let scope = format!(
            "{bound}{source}|{}|{}|{}|{}|{}",
            self.query,
            or_null(&self.author),
            or_null(&self.series),
            self.status,
            self.sort
        );
        let Minutes { least, most } = self.minutes;
        if self.genre.is_some() || least.is_some() || most.is_some() {
            return format!("{scope}|{:?}|{least:?}|{most:?}|{:?}", self.genre, self.wpm);
        }
        scope
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ShelfBook {
    pub(super) id: String,
    title: String,
    library: String,
    author: Option<String>,
    progress_percent: i32,
    series: Option<String>,
    #[serde(serialize_with = "provider_json_opt")]
    series_id: Option<String>,
    number: Option<JavaDouble>,
    year: Option<i32>,
    pub(super) status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    words: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rating: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    finished_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cover_state: Option<&'static str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    authors: Vec<Writer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    first_published: Option<i32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AgentBook<'a> {
    id: &'a str,
    title: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    author: Option<&'a str>,
    library: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    series: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    number: Option<JavaDouble>,
    #[serde(skip_serializing_if = "Option::is_none")]
    year: Option<i32>,
    status: &'a str,
    progress_percent: i32,
}

impl ShelfBook {
    pub(super) fn named(id: String, title: String, library: String) -> Self {
        Self {
            id,
            title,
            library,
            author: None,
            progress_percent: 0,
            series: None,
            series_id: None,
            number: None,
            year: None,
            status: "unread",
            words: None,
            rating: None,
            finished_at: None,
            cover_state: None,
            authors: Vec::new(),
            first_published: None,
        }
    }

    pub(super) fn known(mut self, book: Option<&Book>, state: Option<&BookState>) -> Self {
        if let Some(book) = book {
            self.author = book.author().map(str::to_owned);
            self.words = Some(book.word_count).filter(|words| *words > 0);
            self.authors = book_authors(&book.writers);
        }
        if let Some(state) = state {
            self.progress_percent = state.percent;
            self.status = state.status;
        }
        self
    }
    pub(super) fn agent(&self) -> String {
        let book = AgentBook {
            id: &self.id,
            title: &self.title,
            author: self.author.as_deref(),
            library: &self.library,
            series: self.series.as_deref(),
            number: self.number,
            year: self.year,
            status: self.status,
            progress_percent: self.progress_percent,
        };
        serde_json::to_string(&book).unwrap_or_default()
    }

    pub(super) fn opds(&self) -> crate::opds::Book {
        crate::opds::Book {
            id: self.id.clone(),
            title: self.title.clone(),
            library: self.library.clone(),
            author: self.author.clone(),
            series: self.series.clone(),
            number: self.number.map(|n| n.0),
            year: self.year,
        }
    }
}

pub(super) fn book_authors(writers: &[(String, String)]) -> Vec<Writer> {
    writers
        .iter()
        .map(|(id, name)| Writer {
            id: wordperch_accounts_api::permissions::provider_id(id),
            name: name.clone(),
        })
        .collect()
}

pub(super) fn shelf_book(book: &Book, libraries: &[(String, String)], state: Option<&BookState>) -> ShelfBook {
    ShelfBook {
        id: book.id.clone(),
        title: book.title.clone(),
        library: libraries
            .iter()
            .find(|(id, _)| *id == book.library_id)
            .map_or_else(String::new, |(_, name)| name.clone()),
        author: book.author().map(str::to_owned),
        progress_percent: state.map_or(0, |s| s.percent),
        series: book.series_name.clone(),
        series_id: (book.series_books > 1).then(|| book.upstream_series.clone()),
        number: book.number.map(JavaDouble),
        year: book.year,
        status: state.map_or("unread", |s| s.status),
        words: Some(book.word_count).filter(|words| *words > 0),
        rating: None,
        finished_at: None,
        cover_state: None,
        authors: book_authors(&book.writers),
        first_published: None,
    }
}

async fn ready<S: Services>(api: &Arc<Api<S>>, reader: &Reader, age: Option<AgeLimit>) -> Result<bool, Stop> {
    let (p, c) = (reader.grant.id.clone(), reader.connection.clone());
    Ok(api
        .db(move |store| store.read(|db| Ok(S::LibraryCatalogSync::browsable(db, &p, &c, age)?)))
        .await?)
}

pub(super) fn joined<K>(upstream: &Upstream<K>, reader: &Reader) -> bool {
    !upstream.others.is_empty() || upstream.source.connection != reader.connection
}

pub(super) async fn view<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
) -> Result<(Upstream<S::KavitaClient>, View, bool), Stop> {
    let upstream = combined(api, reader).await?;
    let view = upstream.view();
    let is_ready = joined(&upstream, reader) || ready(api, reader, upstream.age).await?;
    Ok((upstream, view, is_ready))
}

pub(super) async fn books<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
) -> Result<axum::response::Response, Stop> {
    let shown = if display {
        Some(early(token(api, parts, true).await)?)
    } else {
        None
    };
    let cursor = param(&parts.uri, "cursor");
    let ask = shelf_ask(parts);
    let Some(ask) = ask.filter(|_| cursor.as_ref().is_none_or(|c| utf16::utf16_len(c) <= MAX_CURSOR)) else {
        return Err(Stop::Reply(error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_catalog_query",
        )));
    };
    let token = match shown {
        Some(token) => token,
        None => early(token(api, parts, false).await)?,
    };
    let reader = reader(api, token, display).await?;
    let bound = match &reader.device {
        Some(device) => format!("display/{device}/"),
        None => String::new(),
    };
    Ok(ok(&any_shelf(api, &reader, &ask, cursor.as_deref(), &bound).await?))
}

async fn any_shelf<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    ask: &Ask,
    cursor: Option<&str>,
    bound: &str,
) -> Result<Shelf, Stop> {
    let live = cursor.is_some_and(|c| c.starts_with("live."));
    let listed = if live {
        None
    } else {
        catalog_shelf(api, reader, ask, cursor, bound).await?
    };
    match listed {
        Some(shelf) => Ok(shelf),
        None => live::shelf(api, reader, ask, cursor, bound).await,
    }
}

pub(super) async fn app_shelf<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    status: &str,
    cursor: Option<&str>,
) -> Result<(Vec<ShelfBook>, Option<String>), Stop> {
    let ask = Ask {
        query: String::new(),
        author: None,
        series: None,
        status: status.to_owned(),
        sort: "added".into(),
        shelf: None,
        wpm: None,
        genre: None,
        minutes: Minutes::default(),
    };
    let shelf = any_shelf(api, reader, &ask, cursor, "").await?;
    Ok((shelf.books, shelf.next_cursor))
}

async fn catalog_shelf<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    ask: &Ask,
    cursor: Option<&str>,
    bound: &str,
) -> Result<Option<Shelf>, Stop> {
    let (upstream, view, is_ready) = view(api, reader).await?;
    if !is_ready {
        return Ok(None);
    }
    let first = if joined(&upstream, reader) {
        arriving(api, &upstream).await?
    } else {
        FirstSync::default()
    };
    let scope = ask.scope(bound, "catalog");
    let at = cursor.map(|c| decode(api, reader, &scope, c)).transpose()?;
    let (r, libraries, ask) = (reader.clone(), upstream.libraries.clone(), ask.clone());
    let page = i64::from(api.config.catalog_page_size);
    let (shelf, next) = api
        .db(move |store| {
            store.read(|db| {
                let shelving = Shelving {
                    view: &view,
                    libraries: &libraries,
                    ask: &ask,
                };
                shelf_page::<S>(db, &r, shelving, at.as_ref(), page)
            })
        })
        .await?;
    let next_cursor = next.map(|n| encode(api, reader, &scope, &n)).transpose()?;
    Ok(Some(Shelf {
        next_cursor,
        syncing: first.syncing,
        arriving: first.arriving,
        arriving_from: first.from,
        ..shelf
    }))
}

pub(in crate::api) async fn detail_reader<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    id: &str,
    missing: &'static str,
) -> Result<(Reader, Upstream<S::KavitaClient>, View), Stop> {
    let token = early(token(api, parts, display).await)?;
    if !provider_id(id) {
        return Err(Stop::Reply(super::support::failure(&Error::Failure(missing))));
    }
    let reader = reader(api, token, display).await?;
    let (upstream, view) = detail_view(api, &reader).await?;
    Ok((reader, upstream, view))
}

async fn detail_view<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
) -> Result<(Upstream<S::KavitaClient>, View), Stop> {
    let (upstream, view, is_ready) = view(api, reader).await?;
    if !is_ready {
        return Err(Stop::Fail(Error::Failure("catalog_not_ready")));
    }
    Ok((upstream, view))
}

pub(super) async fn app_search<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    text: String,
) -> Result<Vec<ShelfBook>, Stop> {
    if text.is_empty() {
        return Ok(Vec::new());
    }
    if !ready(api, reader, None).await? {
        return live_search(api, reader, text).await;
    }
    Ok(super::search::search_for(api, reader, text, None).await?.books)
}

pub(super) async fn live_search<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    text: String,
) -> Result<Vec<ShelfBook>, Stop> {
    live::search(api, reader, text).await
}

pub(super) async fn preview<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut super::account::Call,
) -> Result<axum::response::Response, Stop> {
    if !super::account::trusted(api, &call.parts) {
        return Err(super::account::untrusted());
    }
    let rules: shelves::Rules = call.json(20_000, "invalid_shelf").await?;
    let wpm = param(&call.parts.uri, "wpm").and_then(|w| int(&w));
    let token = token(api, &call.parts, false).await?;
    if !S::LibraryShelves::rules_valid(&rules) {
        return Err(Stop::Fail(Error::Failure("invalid_shelf")));
    }
    let reader = reader(api, token, false).await?;
    let (_, view, is_ready) = view(api, &reader).await?;
    if !is_ready {
        return Ok(ok(&json!({"books": 0, "sample": []})));
    }
    let (g, c) = (reader.grant.clone(), reader.connection.clone());
    let page = api
        .db(move |store| {
            store.read(|db| {
                if !S::AccountsReader::still_current(db, &g, &c, now())? {
                    return Err(Error::Failure("sign_in_required"));
                }
                let states = S::LibraryCatalogStates::reading_states(db, &g.id, &c)?;
                let (reading, finished) = split(&states);
                let base = Query {
                    limit: 6,
                    ..Query::default()
                };
                let owner = Owner {
                    principal: &g.id,
                    connection: &c,
                };
                let lists = Lists {
                    reading: &reading,
                    finished: &finished,
                };
                let query = rules_query::<S>(&rules, owner, base, lists, wpm);
                Ok(S::LibraryCatalogQuery::view_books(
                    &view,
                    db,
                    &Query { counted: true, ..query },
                )?)
            })
        })
        .await?;
    let sample: Vec<&str> = page.rows.iter().map(|b| b.id.as_str()).collect();
    Ok(ok(&json!({"books": page.total.unwrap_or(0), "sample": sample})))
}

pub(super) async fn next_in_series<S: Services>(api: &Arc<Api<S>>, reader: &Reader, book: &str) -> Option<String> {
    let (b, c) = (book.to_owned(), reader.connection.clone());
    let listed = api
        .db(move |store| store.read(|db| Ok(S::LibraryCatalogQuery::book(db, &c, &b)?)))
        .await
        .ok()??;
    if listed.series_books <= 1 {
        return None;
    }
    let (_, view, is_ready) = view(api, reader).await.ok()?;
    if !is_ready {
        return None;
    }
    let series = listed.upstream_series.clone();
    let rows = api
        .db(move |store| {
            store.read(|db| {
                let found = S::LibraryCatalogQuery::view_books(
                    &view,
                    db,
                    &Query {
                        series: Some(series),
                        sort: "series".into(),
                        limit: 500,
                        ..Query::default()
                    },
                )?;
                Ok(found.rows.into_iter().map(|row| row.id).collect::<Vec<_>>())
            })
        })
        .await
        .ok()?;
    let at = rows.iter().position(|id| id == book)?;
    rows.get(at + 1).cloned()
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
pub(in crate::api) mod tests;
