#![expect(clippy::disallowed_methods, reason = "this SQL moves into its domain crate")]

use std::sync::Arc;
use wordperch_accounts_api::Common as _;
use wordperch_accounts_api::permissions::Permissions as _;
use wordperch_reading_api::edition::Edition as _;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::Response;
use rusqlite::{Connection, OptionalExtension as _};
use wordperch_accounts_api::permissions;
use wordperch_crypto::tokens::verifier;
use wordperch_reading_api::edition::Metadata;
use wordperch_store::{Error, now};

use super::Api;
use super::account::{Call, Private, Stop, early, finish, ok, token};
use super::book::{checked_edition, in_edition};
use super::reading::{href, private_no_content, signed_in};
use super::support::{cookie, error};
use crate::Services;

#[derive(Debug, Clone)]
pub(super) enum Route {
    Manifest(String),
    Block { edition: String, id: String },
    Publication(String),
    PublicationExport(String),
    Section(String),
}

pub(super) fn route(method: &Method, display: bool, edition: &str, action: &str) -> Option<Route> {
    if method != Method::GET {
        return None;
    }
    let edition = edition.to_owned();
    Some(match (display, action) {
        (false, "manifest") => Route::Manifest(edition),
        (false, "publication") => Route::Publication(edition),
        (false, "publication/export") => Route::PublicationExport(edition),
        (true, "section") => Route::Section(edition),
        (false, block) => Route::Block {
            edition,
            id: super::segment(block.strip_prefix("blocks/")?)?,
        },
        _ => return None,
    })
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let call = Call { parts, body };
    let (private, result) = match route {
        Route::Manifest(edition) => (Private::Before, manifest(api, &call.parts, edition).await),
        Route::Block { edition, id } => (Private::Before, block(api, &call.parts, edition, id).await),
        Route::Publication(edition) => (Private::After, publication(api, &call.parts, edition, false).await),
        Route::PublicationExport(edition) => (Private::After, publication(api, &call.parts, edition, true).await),
        Route::Section(edition) => (Private::Before, section(api, &call.parts, edition).await),
    };
    Ok(finish(private, result))
}

async fn manifest<S: Services>(api: &Arc<Api<S>>, parts: &Parts, edition: String) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, false, true).await?;
    checked_edition(api, &reader, &edition, false).await?;
    let manifest = in_edition(api, &reader, move |db, _, _| S::ReadingEdition::manifest(db, &edition)).await?;
    Ok(ok(&manifest))
}

async fn block<S: Services>(api: &Arc<Api<S>>, parts: &Parts, edition: String, id: String) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, false, true).await?;
    checked_edition(api, &reader, &edition, false).await?;
    let block = in_edition(api, &reader, move |db, _, _| {
        S::ReadingEdition::block(db, &edition, &id)
    })
    .await?;
    Ok(ok(&block))
}

async fn publication<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    edition: String,
    export: bool,
) -> Result<Response, Stop> {
    if export {
        permitted(api, parts, |p| p.download).await?;
    }
    let reader = signed_in(api, parts, false, false).await?;
    checked_edition(api, &reader, &edition, false).await?;
    let found = in_edition(api, &reader, move |db, _, _| {
        S::ReadingEdition::publication(db, &edition)
    })
    .await?;
    let package = match found {
        Metadata::Found(package) => package,
        Metadata::None => return Ok(private_no_content()),
    };
    if !export {
        return Ok(ok(&package.publication));
    }
    let mut reply = ok(&package);
    reply.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=wordperch-publication.json"),
    );
    Ok(reply)
}

const READER_COOKIE: &str = "wordperch-reader";
const DISPLAY_COOKIE: &str = "wordperch-display";

pub(super) async fn permitted<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    allows: fn(&permissions::ReaderPermissions) -> bool,
) -> Result<(), Stop> {
    if parts.extensions.get::<super::Respelled>().is_some() {
        return Ok(());
    }
    checked(api, parts, allows).await
}

pub(super) async fn checked<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    allows: fn(&permissions::ReaderPermissions) -> bool,
) -> Result<(), Stop> {
    let keyed = super::script_keys::of(parts).map(super::script_keys::KeyUse::principal);
    let reader = cookie(&parts.headers, READER_COOKIE).map(str::to_owned);
    let display = cookie(&parts.headers, DISPLAY_COOKIE).map(str::to_owned);
    api.db(move |store| {
        store.read(|db| {
            let now = now();
            let found = |sql: &str, token: Option<&str>| -> wordperch_store::Result<Option<String>> {
                principal::<S>(db, sql, token, now)
            };
            let principal = if let Some(keyed) = keyed {
                keyed
            } else if let Some(p) = found(
                "SELECT reader_id FROM reader_session WHERE verifier=? AND expiry>?",
                reader.as_deref(),
            )? {
                Some(p)
            } else {
                found(
                    "SELECT principal_id FROM display_device WHERE verifier=? AND expires_at>?",
                    display.as_deref(),
                )?
            };
            principal.map_or(Ok(true), |p| Ok(allows(&S::AccountsPermissions::read(db, &p)?)))
        })
    })
    .await?
    .then_some(())
    .ok_or_else(|| Stop::Reply(error(StatusCode::FORBIDDEN, "permission_denied")))
}

fn principal<S: Services>(
    db: &Connection,
    sql: &str,
    token: Option<&str>,
    now: i64,
) -> wordperch_store::Result<Option<String>> {
    let Some(token) = token.filter(|t| S::Accounts::token_shaped(t)) else {
        return Ok(None);
    };
    Ok(db
        .query_row(sql, rusqlite::params![verifier(token).as_slice(), now], |r| r.get(0))
        .optional()?)
}

async fn section<S: Services>(api: &Arc<Api<S>>, parts: &Parts, edition: String) -> Result<Response, Stop> {
    let token = early(token(api, parts, true).await)?;
    let wanted = early(
        href(parts)
            .filter(|h| !wordperch_core::utf16::is_blank(h))
            .ok_or(Stop::Fail(Error::Failure("invalid_display_request"))),
    )?;
    let reader = super::catalog::reader(api, token, true).await?;
    checked_edition(api, &reader, &edition, false).await?;
    let found = in_edition(api, &reader, move |db, _, _| {
        S::ReadingEdition::section(db, &edition, &wanted)
    })
    .await?;
    Ok(ok(&found))
}
