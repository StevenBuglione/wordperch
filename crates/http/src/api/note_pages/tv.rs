use std::collections::HashSet;
use std::sync::Arc;

use axum::http::Method;
use axum::http::request::Parts;
use axum::response::Response;
use rusqlite::Connection;
use wordperch_accounts_api::reader::Grant;
use wordperch_contract::types::{NotePage, NotePageHistory, NotebookHome};
use wordperch_notebook_api::Notebook as _;
use wordperch_store::{Error, now_millis};

use super::super::Api;
use super::super::account::{Stop, ok, personal};
use super::super::book::with_book;
use super::super::catalog::Reader;
use super::super::mcp::visible;
use super::super::reading::signed_in;
use super::super::support::{language, query};
use super::{put_back, unnumbered};
use crate::{Ports, Services};

const GONE: &str = "notebook_page_not_found";
const NO_CHANGE: &str = "notebook_change_not_found";

#[derive(Debug, Clone)]
pub(in crate::api) enum Route {
    Books,
    Book(String),
    Page(String),
    History(String),
    Undo { page: String, change: String },
}

impl Route {
    pub(super) const fn writes(&self) -> bool {
        matches!(self, Self::Undo { .. })
    }
}

pub(super) fn route(method: &Method, rest: &str) -> Option<Route> {
    let segment = super::super::segment;
    let parts: Vec<&str> = rest.split('/').collect();
    match (method, parts.as_slice()) {
        (&Method::GET, [""]) => Some(Route::Books),
        (&Method::GET, ["", "books", book]) => Some(Route::Book(segment(book)?)),
        (&Method::GET, ["", "pages", page]) => Some(Route::Page(segment(page)?)),
        (&Method::GET, ["", "pages", page, "changes"]) => Some(Route::History(segment(page)?)),
        (&Method::POST, ["", "pages", page, "changes", change, "undo"]) => Some(Route::Undo {
            page: segment(page)?,
            change: segment(change)?,
        }),
        _ => None,
    }
}

pub(super) async fn answered<S: Services>(api: &Arc<Api<S>>, parts: &Parts, route: &Route) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, true, false).await?;
    match route {
        Route::Books => books(api, parts, &reader).await,
        Route::Book(book) => journal(api, parts, &reader, book.clone()).await,
        Route::Page(page) => {
            let mut page = open_page(api, parts, &reader, page).await?;
            let linked = page.links.iter().chain(&page.linked_from);
            let seen = seen(api, &reader, linked.map(|link| link.book.as_deref())).await?;
            page.links.retain(|link| may(&seen, link.book.as_deref()));
            page.linked_from.retain(|link| may(&seen, link.book.as_deref()));
            Ok(ok(&page))
        }
        Route::History(page) => {
            open_page(api, parts, &reader, page).await?;
            let before = query(&parts.uri, "before").map(|before| before.parse::<i64>());
            let before = before
                .transpose()
                .map_err(|_| Stop::Fail(Error::Failure("invalid_notebook")))?;
            Ok(ok(&history(api, parts, page.clone(), before).await?))
        }
        Route::Undo { page, change } => {
            open_page(api, parts, &reader, page).await?;
            undoable(api, parts, &reader, (page, change)).await?;
            undo(api, parts, change.clone()).await
        }
    }
}

fn may(seen: &HashSet<String>, book: Option<&str>) -> bool {
    book.is_none_or(|book| seen.contains(book))
}

async fn seen<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    books: impl Iterator<Item = Option<&str>>,
) -> Result<HashSet<String>, Stop> {
    let books: HashSet<String> = books.flatten().map(str::to_owned).collect();
    visible(api, reader, books.into_iter().collect()).await
}

async fn page<S: Services>(api: &Arc<Api<S>>, parts: &Parts, page: String) -> Result<NotePage, Stop> {
    let read = move |db: &Connection, grant: &Grant, _: i64| super::whole::<S>(db, &grant.id, &page);
    personal(api, parts, true, false, read).await
}

async fn open_page<S: Services>(api: &Arc<Api<S>>, parts: &Parts, reader: &Reader, id: &str) -> Result<NotePage, Stop> {
    let mut page = page(api, parts, id.to_owned()).await?;
    let others = page.pairs.iter().map(|pair| Some(pair.there.book.as_str()));
    let seen = seen(api, reader, std::iter::once(page.page.book.as_deref()).chain(others)).await?;
    if may(&seen, page.page.book.as_deref()) {
        page.pairs.retain(|pair| may(&seen, Some(&pair.there.book)));
        Ok(page)
    } else {
        Err(Stop::Fail(Error::Failure(GONE)))
    }
}

async fn books<S: Services>(api: &Arc<Api<S>>, parts: &Parts, reader: &Reader) -> Result<Response, Stop> {
    let language = language(parts);
    let read = move |db: &Connection, grant: &Grant, _: i64| {
        S::Notebook::home::<Ports<S>>(db, &grant.id, now_millis(), language)
    };
    let mut home: NotebookHome = personal(api, parts, true, false, read).await?;
    let about = match &home.worth_knowing {
        Some(insight) => page(api, parts, insight.page.clone())
            .await
            .ok()
            .map(|page| page.page.book),
        None => None,
    };
    let named = home.books.iter().map(|book| Some(book.book.as_str()));
    let recent = home.recent.iter().map(|card| card.book.as_deref());
    let worth = std::iter::once(about.as_ref().and_then(Option::as_deref));
    let seen = seen(api, reader, named.chain(recent).chain(worth)).await?;
    home.books.retain(|book| seen.contains(&book.book));
    home.recent.retain(|card| may(&seen, card.book.as_deref()));
    home.worth_knowing = home
        .worth_knowing
        .filter(|_| about.is_some_and(|book| may(&seen, book.as_deref())));
    Ok(ok(&home))
}

async fn journal<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    reader: &Reader,
    book: String,
) -> Result<Response, Stop> {
    with_book(api, reader, &book).await?;
    let before = query(&parts.uri, "before");
    let read = move |db: &Connection, grant: &Grant, _: i64| {
        let journal = S::Notebook::journal::<Ports<S>>(db, &grant.id, &book, before.as_deref())?;
        unnumbered::placed::<S>(db, &grant.id, journal)
    };
    Ok(ok(&personal(api, parts, true, false, read).await?))
}

async fn history<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    page: String,
    before: Option<i64>,
) -> Result<NotePageHistory, Stop> {
    let read = move |db: &Connection, grant: &Grant, _: i64| S::Notebook::history(db, &grant.id, &page, before);
    personal(api, parts, true, false, read).await
}

async fn undoable<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    reader: &Reader,
    (id, change): (&str, &str),
) -> Result<(), Stop> {
    let mut before = None;
    loop {
        let found = history(api, parts, id.to_owned(), before).await?;
        if let Some(change) = found.changes.iter().find(|one| one.id == change) {
            if change.pages_added > 0 {
                return Err(Stop::Fail(Error::Failure(NO_CHANGE)));
            }
            for touched in change.pages.iter().filter(|touched| touched.page != id) {
                open_page(api, parts, reader, &touched.page).await?;
            }
            return Ok(());
        }
        before = found.next;
        if before.is_none() {
            return Err(Stop::Fail(Error::Failure(NO_CHANGE)));
        }
    }
}

async fn undo<S: Services>(api: &Arc<Api<S>>, parts: &Parts, change: String) -> Result<Response, Stop> {
    let write = move |db: &Connection, grant: &Grant, _: i64| {
        let undone = S::Notebook::undo(db, &grant.id, &change, now_millis())?;
        Ok((grant.id.clone(), undone))
    };
    let (reader, undone) = personal(api, parts, true, true, write).await?;
    api.pages_changed(&reader, Some(&undone.change.id), put_back(&undone));
    Ok(ok(&undone))
}
