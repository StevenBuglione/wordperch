use std::sync::Arc;
use wordperch_reading_api::edition::Edition as _;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, header};
use axum::response::Response;
use wordperch_reading_api::edition::Metadata;
use wordperch_store::Error;

use super::Api;
use super::account::{Call, Private, Stop, early, finish, ok, token};
use super::book::{checked_edition, in_edition};
use super::reading::{href, private_no_content, signed_in};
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
