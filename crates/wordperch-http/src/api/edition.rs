//! A prepared edition's stored text (Kotlin `reading/ReadingRoutes.kt` `manifest` and `blocks`,
//! `content/CatalogRoutes.kt` `publication` and `display/DisplayRoutes.kt` `section`): its blocks, one block with its
//! text, its publication metadata and its export, and a section's whole text for a TV.
//!
//! Every route first checks the reader may read the edition's book ([`super::book`]), then reads only the rows
//! preparing stored ([`wordperch_reading::edition`]). Nothing here opens a book's file, so none of it waits for the
//! book formats (M6). A stored block range outside its text or metadata that doesn't decode answers Kotlin's exception,
//! a plain-text 500 (M10 decision D5).

use std::sync::Arc;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::Response;
use rusqlite::{Connection, OptionalExtension as _};
use wordperch_accounts::{Error, now, permissions};
use wordperch_crypto::tokens::verifier;
use wordperch_reading::edition::{self as stored, Metadata};

use super::Api;
use super::account::{Call, Private, Stop, early, finish, ok, token};
use super::book::{checked_edition, in_edition};
use super::reading::{href, private_no_content, signed_in};
use super::support::{cookie, error};

/// One route, by method and path, with its edition.
#[derive(Debug, Clone)]
pub(super) enum Route {
    Manifest(String),
    Block { edition: String, id: String },
    Publication(String),
    PublicationExport(String),
    Section(String),
}

/// `action` is the path after `editions/{edition}/`; `display` whether it was under `/display`.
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

/// Answers a route, or gives the request back unanswered (`Api::fallback` answers Ktor's bare 500).
pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let call = Call { parts, body };
    let (private, result) = match route {
        Route::Manifest(edition) => (Private::Before, manifest(api, &call.parts, edition).await),
        Route::Block { edition, id } => (Private::Before, block(api, &call.parts, edition, id).await),
        Route::Publication(edition) => (Private::After, publication(api, &call.parts, edition, false).await),
        Route::PublicationExport(edition) => (Private::After, publication(api, &call.parts, edition, true).await),
        Route::Section(edition) => (Private::Before, section(api, &call.parts, edition).await),
    };
    finish(call, private, result)
}

/// `GET /editions/{edition}/manifest`: the edition's blocks. Private before the reader is read.
async fn manifest(api: &Arc<Api>, parts: &Parts, edition: String) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, false, true).await?;
    checked_edition(api, &reader, &edition, false).await?;
    let manifest = in_edition(api, &reader, move |db, _, _| stored::manifest(db, &edition)).await?;
    Ok(ok(&manifest))
}

/// `GET /editions/{edition}/blocks/{id}`: one block with its text. Private before the reader is read.
async fn block(api: &Arc<Api>, parts: &Parts, edition: String, id: String) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, false, true).await?;
    checked_edition(api, &reader, &edition, false).await?;
    let block = in_edition(api, &reader, move |db, _, _| stored::block(db, &edition, &id)).await?;
    Ok(ok(&block))
}

/// `GET /editions/{edition}/publication` and `…/publication/export`: the book's own metadata, 204 when it has none.
/// Private once the answer is known. Exporting needs the download permission, checked before anything else.
async fn publication(api: &Arc<Api>, parts: &Parts, edition: String, export: bool) -> Result<Response, Stop> {
    if export {
        permitted(api, parts, |p| p.download).await?;
    }
    let reader = signed_in(api, parts, false, false).await?;
    checked_edition(api, &reader, &edition, false).await?;
    let found = in_edition(api, &reader, move |db, _, _| stored::publication(db, &edition)).await?;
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

/// Kotlin's `enforceReaderPermissions`, run before anything else of the route: the reader a session cookie names, else
/// the one a TV's names, must have the permission `allows` reads (403 `permission_denied`). A request that names nobody
/// passes, and is refused later. A script's key in `Authorization` names its reader (the owner's names nobody); one
/// in the reader cookie isn't a session, so it names nobody here and the TV's cookie is read instead.
///
/// A request whose path Kotlin's routing reads another way had the check for the path as sent before its route
/// (`Api::serve`), as Kotlin checks it, and passes here.
pub(super) async fn permitted(
    api: &Arc<Api>,
    parts: &Parts,
    allows: fn(&permissions::ReaderPermissions) -> bool,
) -> Result<(), Stop> {
    if parts.extensions.get::<super::Respelled>().is_some() {
        return Ok(());
    }
    checked(api, parts, allows).await
}

/// [`permitted`]'s check itself.
pub(super) async fn checked(
    api: &Arc<Api>,
    parts: &Parts,
    allows: fn(&permissions::ReaderPermissions) -> bool,
) -> Result<(), Stop> {
    let keyed = super::script_keys::of(parts).map(super::script_keys::KeyUse::principal);
    let reader = cookie(&parts.headers, READER_COOKIE).map(str::to_owned);
    let display = cookie(&parts.headers, DISPLAY_COOKIE).map(str::to_owned);
    api.db(move |store| {
        store.read(|db| {
            let now = now();
            let found = |sql: &str, token: Option<&str>| -> wordperch_accounts::Result<Option<String>> {
                principal(db, sql, token, now)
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
            principal.map_or(Ok(true), |p| Ok(allows(&permissions::read(db, &p)?)))
        })
    })
    .await?
    .then_some(())
    .ok_or_else(|| Stop::Reply(error(StatusCode::FORBIDDEN, "permission_denied")))
}

/// `principalFor`'s lookup: the principal a well-formed token names through `sql`.
fn principal(db: &Connection, sql: &str, token: Option<&str>, now: i64) -> wordperch_accounts::Result<Option<String>> {
    let Some(token) = token.filter(|t| wordperch_accounts::token_shaped(t)) else {
        return Ok(None);
    };
    Ok(db
        .query_row(sql, rusqlite::params![verifier(token).as_slice(), now], |r| r.get(0))
        .optional()?)
}

/// `GET /display/editions/{edition}/section?href=`: a section's whole text for a TV. The library, the TV's cookie and
/// the `href` are checked before the reply is private; the rest after.
async fn section(api: &Arc<Api>, parts: &Parts, edition: String) -> Result<Response, Stop> {
    let token = early(token(api, parts, true).await)?;
    let wanted = early(
        href(parts)
            .filter(|h| !wordperch_domain::kotlin::is_blank(h))
            .ok_or(Stop::Fail(Error::Failure("invalid_display_request"))),
    )?;
    let reader = super::catalog::reader(api, token, true).await?;
    checked_edition(api, &reader, &edition, false).await?;
    let found = in_edition(api, &reader, move |db, _, _| stored::section(db, &edition, &wanted)).await?;
    Ok(ok(&found))
}
