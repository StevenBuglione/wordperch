use std::sync::Arc;

use axum::extract::Request;
use axum::http::Method;
use axum::response::Response;
use rusqlite::Connection;
use wordperch_accounts_api::owner_readers::OwnerReaders as _;
use wordperch_contract::types as t;
use wordperch_folders_api::adding::{Adding as _, Shared};
use wordperch_library_api::catalog::Catalog as _;
use wordperch_library_api::copies::Copies as _;
use wordperch_library_api::own_covers::OwnCovers as _;
use wordperch_store::{Error, Result};

use super::super::Api;
use super::super::access;
use super::super::account::{Private, Stop, finish, no_content, ok, trusted, untrusted};
use super::super::changes::Change;
use super::{fitting, gone};
use crate::Services;

#[derive(Debug, Clone)]
pub(in crate::api) enum Route {
    One(String),
    Remove(String),
}

pub(in crate::api) fn route(method: &Method, local: &str) -> Option<Route> {
    let id = super::super::segment(local.strip_prefix("admin/shared-books/")?)?;
    match *method {
        Method::GET => Some(Route::One(id)),
        Method::DELETE => Some(Route::Remove(id)),
        _ => None,
    }
}

pub(in crate::api) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Response {
    let (parts, _) = request.into_parts();
    let result = match route {
        Route::One(id) => one(api, id).await,
        Route::Remove(_) if !trusted(api, &parts) => Err(untrusted()),
        Route::Remove(id) => {
            let admin = access::of(&parts)
                .ok()
                .and_then(|who| who.who().id().map(str::to_owned));
            remove(api, admin, id).await
        }
    };
    finish(Private::Before, result)
}

struct Found {
    entry: String,
    stays: bool,
    shared: Shared,
}

fn found<S: Services>(db: &Connection, book: &str) -> Result<Found> {
    let missing = Error::Failure("book_not_found");
    let Some((entry, stays)) = S::LibraryCopies::added(db, book)? else {
        return Err(missing);
    };
    let shared = S::Adding::shared(db, &entry)?.ok_or(missing)?;
    Ok(Found { entry, stays, shared })
}

pub(in crate::api) fn is_shared<S: Services>(db: &Connection, book: &str) -> Result<bool> {
    let Some((entry, _)) = S::LibraryCopies::added(db, book)? else {
        return Ok(false);
    };
    Ok(S::Adding::shared(db, &entry)?.is_some())
}

async fn one<S: Services>(api: &Arc<Api<S>>, id: String) -> std::result::Result<Response, Stop> {
    let book = api
        .db(move |store| {
            store.read(|db| {
                let Found { stays, shared, .. } = found::<S>(db, &id)?;
                let by = match &shared.by {
                    Some(reader) => S::AccountsOwnerReaders::name(db, reader)?,
                    None => None,
                };
                Ok(t::SharedBook {
                    title: S::LibraryCatalog::title(db, &id)?,
                    by,
                    added_at: shared.added_at,
                    stays,
                })
            })
        })
        .await?;
    Ok(ok(&book))
}

async fn remove<S: Services>(
    api: &Arc<Api<S>>,
    admin: Option<String>,
    id: String,
) -> std::result::Result<Response, Stop> {
    let by = api
        .db(move |store| {
            store.write(|tx| {
                let now = wordperch_store::now();
                let Found { entry, shared, .. } = found::<S>(tx, &id)?;
                fitting::leave::<S>(tx, &entry, now)?;
                S::LibraryOwnCovers::removed(tx, &entry)?;
                S::Adding::take_down(tx, &entry, now)?;
                Ok(shared.by)
            })
        })
        .await?;
    gone(api, admin.or(by).as_deref().unwrap_or_default()).await;
    api.live.changed_for_all_but(None, Change::Shelf);
    Ok(no_content())
}
