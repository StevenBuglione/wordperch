use std::sync::Arc;

use axum::body::Body;
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use rusqlite::Connection;
use wordperch_accounts_api::reader::Grant;
use wordperch_contract::types::{NotePage, NotePageEdit, NotePageInput, NotePageUndone, OnePageRequest};
use wordperch_core::reading::shared::is_uuid;
use wordperch_notebook_api::{Draft, Edits, NewPage, Notebook as _, Operation, Outcome, PageEdit, Search, Step};
use wordperch_store::{Error, now_millis, uuid};

use super::Api;
use super::account::{Call, Private, Stop, finish, id_in, ok, personal, sent_from_here, token};
use super::ai::reply;
use super::book::with_book;
use super::catalog::reader;
use super::export::disposition;
use super::support::{language, private, private_json, query};
use super::tidying::whole::{by_hand, offered};
use crate::{Ports, Services};

mod tv;
mod unnumbered;
mod way;

const LARGEST: usize = 4_000_000;

#[derive(Debug, Clone)]
pub(super) enum Route {
    Home,
    List,
    Create,
    Page(String),
    Delete(String),
    History(String),
    Change(String),
    Markdown(String),
    Undo(String),
    RemovePair(String),
    Journal(String),
    OnePage(String),
    Way(way::Route),
    Tv(tv::Route),
}

impl Route {
    const fn writes(&self) -> bool {
        match self {
            Self::Create
            | Self::Delete(_)
            | Self::Change(_)
            | Self::Undo(_)
            | Self::RemovePair(_)
            | Self::OnePage(_) => true,
            Self::Way(route) => route.writes(),
            Self::Tv(route) => route.writes(),
            Self::Home | Self::List | Self::Page(_) | Self::History(_) | Self::Markdown(_) | Self::Journal(_) => false,
        }
    }
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    if let Some(rest) = local.strip_prefix("display/me/notebook") {
        return tv::route(method, rest).map(Route::Tv);
    }
    let rest = local.strip_prefix("me/notebook")?;
    if rest.is_empty() {
        return (method == Method::GET).then_some(Route::Home);
    }
    let rest = rest.strip_prefix('/')?;
    if let Some(rest) = rest.strip_prefix("way") {
        return way::route(method, rest).map(Route::Way);
    }
    if let Some(change) = rest.strip_prefix("changes/") {
        let change = super::segment(change.strip_suffix("/undo")?)?;
        return (method == Method::POST).then_some(Route::Undo(change));
    }
    if let Some(pair) = rest.strip_prefix("pairs/") {
        let pair = super::segment(pair)?;
        return (method == Method::DELETE).then_some(Route::RemovePair(pair));
    }
    if let Some(book) = rest.strip_prefix("books/") {
        if let Some(book) = book.strip_suffix("/one-page") {
            let book = super::segment(book)?;
            return (method == Method::POST).then_some(Route::OnePage(book));
        }
        let book = super::segment(book)?;
        return (method == Method::GET).then_some(Route::Journal(book));
    }
    let Some(path) = rest.strip_prefix("pages/") else {
        return match (method, rest) {
            (&Method::GET, "pages") => Some(Route::List),
            (&Method::POST, "pages") => Some(Route::Create),
            _ => None,
        };
    };
    let (page, part) = path.split_once('/').unwrap_or((path, ""));
    let page = super::segment(page)?;
    match (method, part) {
        (&Method::GET, "") => Some(Route::Page(page)),
        (&Method::DELETE, "") => Some(Route::Delete(page)),
        (&Method::GET, "changes") => Some(Route::History(page)),
        (&Method::POST, "changes") => Some(Route::Change(page)),
        (&Method::GET, "markdown") => Some(Route::Markdown(page)),
        _ => None,
    }
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    Ok(finish(Private::Before, answered(api, &mut call, &route).await))
}

async fn answered<S: Services>(api: &Arc<Api<S>>, call: &mut Call, route: &Route) -> Result<Response, Stop> {
    if route.writes() {
        sent_from_here(api, &call.parts)?;
    }
    match route {
        Route::Home => {
            let language = language(&call.parts);
            let read = move |db: &Connection, grant: &Grant, now: i64| {
                let mut home = S::Notebook::home::<Ports<S>>(db, &grant.id, now_millis(), language)?;
                home.resting = super::tidying::why_resting::<S>(db, &grant.id, now)?.map(str::to_owned);
                Ok(home)
            };
            Ok(ok(&personal(api, &call.parts, false, false, read).await?))
        }
        Route::List => list(api, &call.parts).await,
        Route::Create => create(api, call).await,
        Route::Page(page) => {
            let page = page.clone();
            let read = move |db: &Connection, grant: &Grant, _: i64| whole::<S>(db, &grant.id, &page);
            Ok(ok(&personal(api, &call.parts, false, false, read).await?))
        }
        Route::Delete(page) => {
            let edits = Edits::by_hand(uuid()?, Step::Delete(page.clone()));
            apply(api, &call.parts, edits, StatusCode::OK).await
        }
        Route::History(page) => history(api, &call.parts, page.clone()).await,
        Route::Change(page) => change(api, call, page.clone()).await,
        Route::Markdown(page) => markdown(api, &call.parts, page.clone()).await,
        Route::Undo(change) => undo(api, &call.parts, change.clone()).await,
        Route::RemovePair(pair) => remove_pair(api, &call.parts, pair.clone()).await,
        Route::Journal(book) => {
            let (book, before) = (book.clone(), query(&call.parts.uri, "before"));
            let read = move |db: &Connection, grant: &Grant, _: i64| {
                let journal = S::Notebook::journal::<Ports<S>>(db, &grant.id, &book, before.as_deref())?;
                offered::<S>(db, &grant.id, unnumbered::placed::<S>(db, &grant.id, journal)?)
            };
            Ok(ok(&personal(api, &call.parts, false, false, read).await?))
        }
        Route::OnePage(book) => one_page(api, call, book).await,
        Route::Way(route) => way::answered(api, call, route).await,
        Route::Tv(route) => tv::answered(api, &call.parts, route).await,
    }
}

async fn one_page<S: Services>(api: &Arc<Api<S>>, call: &mut Call, book: &str) -> Result<Response, Stop> {
    let input: OnePageRequest = call.json(1_000, "invalid_notebook").await?;
    if !is_uuid(&input.operation_id) {
        return Err(Stop::Fail(Error::Failure("invalid_notebook")));
    }
    id_in(book, 1..=64, "book_not_found")?;
    let token = token(api, &call.parts, false).await?;
    let grant = reader(api, token, false).await?;
    with_book(api, &grant, book).await?;
    let task = by_hand(api, &grant.grant.id, book.to_owned(), input.operation_id).await?;
    Ok(reply(&task))
}

async fn list<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let wanted = |name: &str| query(&parts.uri, name).filter(|value| !value.is_empty());
    let search = Search {
        q: wanted("q"),
        book: wanted("book"),
        kind: wanted("kind"),
        before: wanted("before"),
    };
    let read = move |db: &Connection, grant: &Grant, _: i64| S::Notebook::pages::<Ports<S>>(db, &grant.id, &search);
    Ok(ok(&personal(api, parts, false, false, read).await?))
}

async fn history<S: Services>(api: &Arc<Api<S>>, parts: &Parts, page: String) -> Result<Response, Stop> {
    let before = match query(&parts.uri, "before") {
        None => None,
        Some(before) => Some(
            before
                .parse::<i64>()
                .map_err(|_| Stop::Fail(Error::Failure("invalid_notebook")))?,
        ),
    };
    let read = move |db: &Connection, grant: &Grant, _: i64| S::Notebook::history(db, &grant.id, &page, before);
    Ok(ok(&personal(api, parts, false, false, read).await?))
}

async fn markdown<S: Services>(api: &Arc<Api<S>>, parts: &Parts, page: String) -> Result<Response, Stop> {
    let language = language(parts);
    let read =
        move |db: &Connection, grant: &Grant, _: i64| S::Notebook::markdown::<Ports<S>>(db, &grant.id, &page, language);
    let page = personal(api, parts, false, false, read).await?;
    let mut reply = Response::new(Body::from(page.text));
    let headers = reply.headers_mut();
    private(headers);
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/markdown; charset=utf-8"),
    );
    let name = disposition(&format!("{}.md", page.file));
    let name = name.map_err(|()| Error::Internal("the page's name can't be sent"))?;
    headers.insert(header::CONTENT_DISPOSITION, name);
    Ok(reply)
}

async fn create<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    let input: NotePageInput = call.json(LARGEST, "invalid_notebook").await?;
    if let Some(book) = &input.book {
        id_in(book, 1..=64, "book_not_found")?;
        let token = token(api, &call.parts, false).await?;
        with_book(api, &reader(api, token, false).await?, book).await?;
    }
    let blocks = input.blocks.unwrap_or_default().into_iter();
    let page = NewPage {
        id: input.id,
        title: input.title,
        kind: input.kind,
        book: input.book,
        layout: input.layout,
        blocks: blocks
            .map(|block| Draft {
                block,
                places: Vec::new(),
            })
            .collect(),
        places: Vec::new(),
    };
    let edits = Edits::by_hand(input.operation_id, Step::Make(page));
    apply(api, &call.parts, edits, StatusCode::CREATED).await
}

async fn change<S: Services>(api: &Arc<Api<S>>, call: &mut Call, page: String) -> Result<Response, Stop> {
    let input: NotePageEdit = call.json(LARGEST, "invalid_notebook").await?;
    let operations = input.operations.into_iter();
    let edit = PageEdit {
        page,
        revision: input.revision,
        operations: operations
            .map(|operation| Operation {
                operation,
                places: Vec::new(),
            })
            .collect(),
    };
    let edits = Edits::by_hand(input.operation_id, Step::Edit(edit));
    apply(api, &call.parts, edits, StatusCode::OK).await
}

async fn apply<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    edits: Edits,
    done: StatusCode,
) -> Result<Response, Stop> {
    let write = move |db: &Connection, grant: &Grant, _: i64| {
        Ok(
            match S::Notebook::apply::<Ports<S>>(db, &grant.id, &edits, now_millis())? {
                Outcome::Conflict(conflict) => Err(conflict),
                Outcome::Applied(applied) => Ok((
                    grant.id.clone(),
                    S::Notebook::answer(db, &grant.id, &applied)?,
                    applied.repeated,
                )),
            },
        )
    };
    match personal(api, parts, false, true, write).await? {
        Err(conflict) => Ok(private_json(StatusCode::CONFLICT, &conflict)),
        Ok((reader, changed, repeated)) => {
            if !repeated {
                let pages = changed.change.pages.iter().map(|at| (at.page.clone(), at.revision));
                api.pages_changed(&reader, Some(&changed.change.id), pages.collect());
            }
            Ok(private_json(done, &changed))
        }
    }
}

fn whole<S: Services>(db: &Connection, reader: &str, id: &str) -> wordperch_store::Result<NotePage> {
    let mut page = S::Notebook::page(db, reader, id)?;
    page.pairs = S::Notebook::pairs::<Ports<S>>(db, reader, id)?;
    Ok(page)
}

async fn remove_pair<S: Services>(api: &Arc<Api<S>>, parts: &Parts, pair: String) -> Result<Response, Stop> {
    let write = move |db: &Connection, grant: &Grant, _: i64| {
        let mut touched = Vec::new();
        for page in S::Notebook::remove_pair(db, &grant.id, &pair, now_millis())? {
            if let Ok(held) = S::Notebook::page(db, &grant.id, &page) {
                touched.push((page, held.page.revision));
            }
        }
        Ok((grant.id.clone(), touched))
    };
    let (reader, touched) = personal(api, parts, false, true, write).await?;
    api.pages_changed(&reader, None, touched);
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn undo<S: Services>(api: &Arc<Api<S>>, parts: &Parts, change: String) -> Result<Response, Stop> {
    let write = move |db: &Connection, grant: &Grant, _: i64| {
        let undone = S::Notebook::undo(db, &grant.id, &change, now_millis())?;
        Ok((grant.id.clone(), undone))
    };
    let (reader, undone) = personal(api, parts, false, true, write).await?;
    api.pages_changed(&reader, Some(&undone.change.id), put_back(&undone));
    Ok(ok(&undone))
}

pub(super) fn put_back(undone: &NotePageUndone) -> Vec<(String, i64)> {
    let gone = undone
        .change
        .pages
        .iter()
        .filter(|at| undone.removed.contains(&at.page));
    let gone = gone.map(|at| (at.page.clone(), at.revision + 1));
    let here = undone.pages.iter().map(|card| (card.id.clone(), card.revision));
    here.chain(gone).collect()
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
pub(in crate::api) mod tests;
