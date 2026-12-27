use std::sync::Arc;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_library_api::fonts::FontsCalls as _;

use axum::body::{Body, Bytes};
use axum::http::request::Parts;
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse as _, Response};
use wordperch_library_api::fonts;
use wordperch_store::Error;

use super::super::Api;
use super::super::support::{failure, private};
use super::{Call, Private, Stop, act, early, id_in, no_content, ok, read, token, trusted, untrusted};
use crate::Services;

#[derive(Debug, Clone)]
pub(in crate::api) enum Route {
    List { display: bool },
    File { display: bool, id: String },
    Add,
    Rename(String),
    Remove(String),
}

pub(super) async fn serve<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    route: Route,
) -> (Private, Result<Response, Stop>) {
    match route {
        Route::List { display } => (
            Private::Before,
            read(api, &call.parts, display, |db, g| Ok(S::LibraryFonts::list(db, &g.id)?)).await,
        ),
        Route::File { display, id } => (Private::After, font_file(api, &call.parts, display, id).await),
        Route::Add => (Private::Before, add_font(api, call).await),
        Route::Rename(id) => (Private::Before, rename_font(api, call, id).await),
        Route::Remove(id) => (Private::After, remove_font(api, &call.parts, id).await),
    }
}

async fn font_file<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool, id: String) -> Result<Response, Stop> {
    id_in(&id, 8..=64, "font_not_found")?;
    let token = token(api, parts, display).await?;
    let (bytes, sha) = act(api, token, display, false, move |db, g, _| {
        S::LibraryFonts::data(db, &g.id, &id)
    })
    .await?;
    let kind = if bytes.len() >= 4 && bytes.first() == Some(&b'O') {
        "font/otf"
    } else {
        "font/ttf"
    };
    let mut reply = Body::from(bytes).into_response();
    let headers = reply.headers_mut();
    private(headers);
    if let Ok(etag) = HeaderValue::from_str(&format!("\"{sha}\"")) {
        headers.insert(header::ETAG, etag);
    }
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    Ok(reply)
}

async fn add_font<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    let result = add_checked_font(api, call).await;
    drain(std::mem::take(&mut call.body), DRAIN).await;
    result
}

async fn add_checked_font<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let too_large = || Stop::Reply(failure(&Error::Failure("font_too_large")));
    let limit = wordperch_content::fonts::MAX_UPLOAD;
    let length = call
        .parts
        .headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok());
    if length
        .and_then(|v| v.parse::<u64>().ok())
        .is_some_and(|n| u64::try_from(limit).is_ok_and(|limit| n > limit))
    {
        return Err(too_large());
    }
    let bytes = upload(std::mem::take(&mut call.body), limit)
        .await
        .ok_or_else(too_large)?;
    call.body = Body::from(bytes.clone());
    let name = font_name(&call.parts);
    let token = token(api, &call.parts, false).await?;
    let now = wordperch_store::now();
    let signed_in = token.clone();
    api.db(move |store| S::AccountsReader::signed_in(store, signed_in.as_deref(), false, now))
        .await?;
    let checked = tokio::task::spawn_blocking(move || wordperch_content::fonts::check(&bytes))
        .await
        .map_err(|_| Stop::Fail(Error::Internal("the font check failed")))?
        .map_err(|refused| Stop::Fail(Error::Failure(refused.code())))?;
    let font = act(api, token, false, true, move |db, g, now| {
        S::LibraryFonts::add(db, &g.id, &name, &checked, now)
    })
    .await?;
    Ok(ok(&font))
}

pub(in crate::api) const DRAIN: usize = 64 * 1024 * 1024;

pub(in crate::api) async fn upload(mut body: Body, limit: usize) -> Option<Bytes> {
    use http_body_util::BodyExt as _;
    let mut bytes = Vec::new();
    while let Some(frame) = body.frame().await {
        let Ok(data) = frame.ok()?.into_data() else {
            continue;
        };
        if bytes.len() + data.len() > limit {
            drain(body, DRAIN.saturating_sub(bytes.len() + data.len())).await;
            return None;
        }
        bytes.extend_from_slice(&data);
    }
    Some(Bytes::from(bytes))
}

pub(in crate::api) async fn drain(mut body: Body, mut left: usize) {
    use http_body_util::BodyExt as _;
    while let Some(Ok(frame)) = body.frame().await {
        let read = frame.data_ref().map_or(0, Bytes::len);
        if read >= left {
            return;
        }
        left -= read;
    }
}

fn font_name(parts: &Parts) -> String {
    super::super::support::query(&parts.uri, "name").unwrap_or_default()
}

async fn rename_font<S: Services>(api: &Arc<Api<S>>, call: &mut Call, id: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    early(id_in(&id, 8..=64, "font_not_found"))?;
    let change: fonts::Rename = call.json(1_000, "invalid_font_name").await?;
    let token = token(api, &call.parts, false).await?;
    if !change.valid() {
        return Err(Stop::Fail(Error::Failure("invalid_font_name")));
    }
    let listed = act(api, token, false, true, move |db, g, _| {
        S::LibraryFonts::rename(db, &g.id, &id, &change.family)
    })
    .await?;
    Ok(ok(&listed))
}

async fn remove_font<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    id_in(&id, 8..=64, "font_not_found")?;
    let token = token(api, parts, false).await?;
    act(api, token, false, true, move |db, g, _| {
        S::LibraryFonts::remove(db, &g.id, &id)
    })
    .await?;
    Ok(no_content())
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;
