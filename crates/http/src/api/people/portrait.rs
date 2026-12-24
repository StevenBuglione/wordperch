use std::sync::Arc;

use axum::body::Body;
use axum::http::request::Parts;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use wordperch_library_api::catalog::query::{Query, QueryCalls as _};
use wordperch_library_api::people::{Kind, People as _, PortraitFiles as _, Size};
use wordperch_sources_api::ENGLISH;
use wordperch_store::Error;

use super::super::Api;
use super::super::account::Stop;
use super::super::browse::detail_reader;
use super::super::support::{error, private, query as param};
use crate::Services;

fn size(asked: Option<&str>) -> Result<Size, Stop> {
    match asked {
        Some("small") => Ok(Size::Small),
        Some("large") | None => Ok(Size::Large),
        Some(_) => Err(Stop::Reply(error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_portrait_size",
        ))),
    }
}

pub(in crate::api) async fn author_portrait<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    id: String,
) -> Result<Response, Stop> {
    let (reader, _, view) = detail_reader(api, parts, display, &id, "author_not_found").await?;
    let size = size(param(&parts.uri, "size").as_deref())?;
    let files = S::LibraryPortraits::new(&api.config.assets);
    let (version, bytes) = api
        .db(move |store| {
            store.read(|db| {
                let query = Query {
                    author: Some(id.clone()),
                    limit: 1,
                    ..Query::default()
                };
                if S::LibraryCatalogQuery::view_books(&view, db, &query)?.rows.is_empty() {
                    return Err(Error::Failure("author_not_found"));
                }
                let missing = Error::Failure("portrait_not_found");
                let Some(portrait) = super::details::<S>(db, &reader.connection, &id, ENGLISH)?.portrait else {
                    return Err(missing);
                };
                let bytes = if portrait.origin.kind == Kind::Admin {
                    S::LibraryPeople::uploaded(db, &portrait.version, size)?
                } else {
                    files
                        .read(&portrait.version, size)
                        .map_err(|_| Error::Internal("the portrait could not be read"))?
                };
                Ok((portrait.version, bytes.ok_or(missing)?))
            })
        })
        .await?;
    let current = param(&parts.uri, "v").is_some_and(|asked| asked == version);
    let mut reply = (StatusCode::OK, Body::from(bytes)).into_response();
    let headers = reply.headers_mut();
    private(headers);
    if current {
        headers.insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("private, max-age=31536000, immutable"),
        );
    }
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("image/jpeg"));
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    Ok(reply)
}
