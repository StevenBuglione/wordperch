use std::sync::Arc;

use axum::http::request::Parts;
use rusqlite::Connection;
use wordperch_contract::types as t;
use wordperch_folders_api::NATIVE;
use wordperch_folders_api::adding::{Added, Adding as _, At, Places, Reason, State, There};
use wordperch_library_api::catalog::query::{Book, QueryCalls as _};
use wordperch_library_api::copies::Copies as _;

use super::super::access::{self, Admitted};
use super::super::account::{Stop, personal};
use super::super::{Api, catalog};
use super::{count, may_share, place, wire_audience};
use crate::Services;

pub(super) struct Shown {
    pub(super) may_share: bool,
    pub(super) items: Vec<t::AddedBook>,
}

struct Found {
    shown: Shown,
    unlisted: Option<String>,
}

pub(super) async fn all<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Shown, Stop> {
    settled(api, parts, None).await
}

pub(super) async fn one<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<t::AddedBook, Stop> {
    settled(api, parts, Some(id))
        .await?
        .items
        .pop()
        .ok_or(Stop::Fail(wordperch_store::Error::Failure("added_book_not_found")))
}

async fn settled<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: Option<String>) -> Result<Shown, Stop> {
    let found = look(api, parts, id.clone()).await?;
    let Some(reader) = found.unlisted else {
        return Ok(found.shown);
    };
    catalog::native::list(api, &reader).await?;
    Ok(look(api, parts, id).await?.shown)
}

async fn look<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: Option<String>) -> Result<Found, Stop> {
    let who = access::of(parts)?.clone();
    let places = api.places();
    personal(api, parts, false, false, move |db, grant, now| {
        let at = At {
            places: &places,
            reader: &grant.id,
            now,
        };
        found::<S>(db, at, &who, id.as_deref())
    })
    .await
}

fn found<S: Services>(db: &Connection, at: At<'_>, who: &Admitted, id: Option<&str>) -> wordperch_store::Result<Found> {
    let may_share = may_share::<S>(db, who)?;
    let added = match id {
        Some(id) => vec![S::Adding::item(db, at, id)?],
        None => S::Adding::items(db, at)?,
    };
    let mut unlisted = None;
    let mut items = Vec::with_capacity(added.len());
    for item in added {
        let book = book::<S>(db, &item)?;
        if book.is_none() && item.book.is_some() {
            continue;
        }
        if book.is_none() && matches!(item.state, State::Added | State::AlreadyThere) {
            unlisted = Some(at.reader.to_owned());
        }
        items.push(wire(item, book, may_share));
    }
    Ok(Found {
        shown: Shown { may_share, items },
        unlisted,
    })
}

fn book<S: Services>(db: &Connection, item: &Added) -> wordperch_store::Result<Option<t::AddedBookFound>> {
    let format = item
        .name
        .rsplit_once('.')
        .map_or_else(String::new, |(_, ending)| ending.to_ascii_lowercase());
    match place(item) {
        Some(There::Entry(entry)) => {
            let Some((copy, id)) = S::LibraryCopies::listed(db, NATIVE, &entry)? else {
                return Ok(None);
            };
            let Some(book) = S::LibraryCatalogQuery::book_by_copy(db, &id, &copy)? else {
                return Ok(None);
            };
            let Some(said) = S::Adding::metadata(db, &entry)? else {
                return Ok(None);
            };
            Ok(Some(t::AddedBookFound {
                series: said.series.map(|name| t::AddedBookSeries {
                    id: book.series_name.is_some().then(|| book.upstream_series.clone()),
                    name,
                    number: said.number,
                }),
                id: book.id,
                title: book.title,
                authors: said.authors,
                format,
                language: said.language,
                cover: said.cover.is_some(),
            }))
        }
        Some(There::Book(id)) => {
            let Some(copy) = S::LibraryCopies::open_to_all(db, &id)? else {
                return Ok(None);
            };
            Ok(S::LibraryCatalogQuery::book_by_copy(db, &id, &copy)?.map(|book| elsewhere(book, format)))
        }
        None => Ok(None),
    }
}

fn elsewhere(book: Book, format: String) -> t::AddedBookFound {
    t::AddedBookFound {
        series: book.series_name.map(|name| t::AddedBookSeries {
            id: Some(book.upstream_series),
            name,
            number: book.number,
        }),
        authors: book.writers.into_iter().map(|(_, name)| name).collect(),
        id: book.id,
        title: book.title,
        format,
        language: book.language,
        cover: true,
    }
}

const fn reason(reason: Reason) -> t::AddedBookReason {
    match reason {
        Reason::Unsupported => t::AddedBookReason::Unsupported,
        Reason::Protected => t::AddedBookReason::Protected,
        Reason::Damaged => t::AddedBookReason::Damaged,
        Reason::Empty => t::AddedBookReason::Empty,
        Reason::Changed => t::AddedBookReason::Changed,
        Reason::NoSpace => t::AddedBookReason::NoSpace,
        Reason::Server => t::AddedBookReason::Server,
    }
}

fn wire(item: Added, book: Option<t::AddedBookFound>, may_share: bool) -> t::AddedBook {
    let state = match item.state {
        State::Uploading => t::AddedBookState::Uploading,
        State::Added if book.is_some() => t::AddedBookState::Added,
        State::AlreadyThere if book.is_some() => t::AddedBookState::AlreadyThere,
        State::Checking | State::Added | State::AlreadyThere => t::AddedBookState::Checking,
        State::Failed => t::AddedBookState::Failed,
    };
    t::AddedBook {
        id: item.id,
        key: item.key,
        name: item.name,
        bytes: count(item.bytes),
        received: count(item.received),
        state,
        reason: item.reason.map(reason),
        retry: item.reason.map(Reason::worth_a_retry),
        audience: wire_audience(item.audience),
        may_share: may_share && item.state != State::AlreadyThere && item.state != State::Failed,
        added_at: item.created_at,
        book,
    }
}

pub(super) fn at<'a>(places: &'a Places, reader: &'a str, now: i64) -> At<'a> {
    At { places, reader, now }
}
