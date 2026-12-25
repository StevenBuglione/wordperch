use std::sync::Arc;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use wordperch_intelligence_api::returning::{ReturningCalls as _, Whose};
use wordperch_intelligence_api::rules::test_me::{Round, round};
use wordperch_library_api::notes::Notes as _;
use wordperch_store::Store;

use super::Api;
use super::account::{Private, Stop, finish, token};
use super::book::with_book;
use super::catalog::reader;
use super::support::{json, private};
use crate::{Ports, Services};

#[derive(Debug, Clone)]
pub(super) enum Route {
    Show { book: String, display: bool },
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    let (display, local) = match local.strip_prefix("display/") {
        Some(rest) => (true, rest),
        None => (false, local),
    };
    let book = local.strip_prefix("books/")?.strip_suffix("/test-me")?;
    let book = super::segment(book)?;
    (*method == Method::GET).then_some(Route::Show { book, display })
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, _) = request.into_parts();
    let Route::Show { book, display } = route;
    Ok(finish(Private::Before, show(api, &parts, book, display).await))
}

fn look<S: Services>(store: &Store, reader: &str, book: &str) -> wordperch_store::Result<Round> {
    let found = store.read(|db| {
        let Some(edition) = S::LibraryNotes::edition_for(db, reader, book)? else {
            return Ok(None);
        };
        let whose = Whose {
            reader,
            book,
            edition: &edition,
        };
        let seen = S::AiReturning::seen::<Ports<S>>(db, whose)?;
        Ok::<_, wordperch_store::Error>(Some((edition, seen)))
    })?;
    let (edition, seen) = found.unwrap_or_default();
    let place = seen.stopped.map(|stopped| stopped.place);
    let place = place.map_or_else(String::new, |place| format!("{}\n{}", place.href, place.offset));
    Ok(round(&seen.limit, seen.told.as_ref(), &format!("{edition}\n{place}")))
}

async fn show<S: Services>(api: &Arc<Api<S>>, parts: &Parts, book: String, display: bool) -> Result<Response, Stop> {
    let token = token(api, parts, display).await?;
    let reader = reader(api, token, display).await?;
    with_book(api, &reader, &book).await?;
    let round = api.db(move |store| look::<S>(store, &reader.grant.id, &book)).await?;
    let mut reply = json(StatusCode::OK, &round);
    private(reply.headers_mut());
    Ok(reply)
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;
