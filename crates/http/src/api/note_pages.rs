use std::sync::Arc;

use axum::extract::Request;
use axum::http::Method;
use axum::response::Response;
use wordperch_store::Error;

use super::Api;
use super::account::{Call, Private, Stop, finish, personal, trusted, untrusted};
use crate::Services;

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
    Journal(String),
}

impl Route {
    const fn writes(&self) -> bool {
        matches!(self, Self::Create | Self::Delete(_) | Self::Change(_) | Self::Undo(_))
    }
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    let rest = local.strip_prefix("me/notebook")?;
    if rest.is_empty() {
        return (method == Method::GET).then_some(Route::Home);
    }
    let rest = rest.strip_prefix('/')?;
    if let Some(change) = rest.strip_prefix("changes/") {
        let change = super::segment(change.strip_suffix("/undo")?)?;
        return (method == Method::POST).then_some(Route::Undo(change));
    }
    if let Some(book) = rest.strip_prefix("books/") {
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
    if route.writes() && !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    personal(api, &call.parts, false, false, |_, _, _| Ok(())).await?;
    Err(Stop::Fail(Error::Failure("notebook_unavailable")))
}
