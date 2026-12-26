mod sized;
#[cfg(test)]
mod tests;

use std::path::Path;
use std::sync::Arc;
use wordperch_accounts_api::household::Household as _;
use wordperch_accounts_api::reader::Reader as _;

use axum::body::Body;
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use rusqlite::Connection;
use wordperch_folders_api::Folders as _;
use wordperch_kavita_api::cover::COVER_TYPES;
use wordperch_library_api::copies::Copies as _;
use wordperch_library_api::showcase::Covers as _;
use wordperch_store::Error;

use super::Api;
use super::account::{Call, Private, Stop, finish, token};
use super::book::{Which, book_cover};
use super::catalog::{native, reader};
use super::prepare::sized::Size;
use super::support::{error, internal, json, private, query};
use crate::Services;

const DEFAULT_NAME: &str = "Home Library";
const FOLDER_WALL: &str = "shared-folders";

#[derive(Debug, Clone)]
pub(super) enum Route {
    Cover { display: bool, book: String },
    Showcase,
    ShowcaseCover(String),
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    if method != Method::GET {
        return None;
    }
    if local == "showcase" {
        return Some(Route::Showcase);
    }
    if let Some(slot) = local.strip_prefix("showcase/") {
        return Some(Route::ShowcaseCover(super::segment(slot)?));
    }
    cover_of(local)
}

fn cover_of(local: &str) -> Option<Route> {
    if let Some(book) = local.strip_prefix("display/covers/") {
        return Some(Route::Cover {
            display: true,
            book: super::segment(book)?,
        });
    }
    let (book, action) = local.strip_prefix("books/")?.split_once('/')?;
    (action == "cover").then_some(())?;
    Some(Route::Cover {
        display: false,
        book: super::segment(book)?,
    })
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let call = Call { parts, body };
    let result = match route {
        Route::Cover { display, book } => cover(api, &call.parts, display, &book).await,
        Route::Showcase => showcase(api).await,
        Route::ShowcaseCover(slot) => showcase_cover(api, &slot).await,
    };
    Ok(finish(Private::After, result))
}

async fn cover<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool, book: &str) -> Result<Response, Stop> {
    let token = token(api, parts, display).await?;
    let reader = reader(api, token, display).await?;
    let found = query(&parts.uri, "of").is_some_and(|of| of == "found");
    let which = if found { Which::Found } else { Which::Shown };
    if let Some(size) = sized::asked(&parts.uri)? {
        let sized = sized::cover(api, &reader, book, which, size).await?;
        let known = sized::known(&parts.headers, &sized.tag);
        if !found && !known && size == Size::Medium {
            let connection = reader.connection.clone();
            show_on_wall(api, connection, book, sized.cover.content_type, &sized.cover.bytes).await;
        }
        return Ok(sized.reply(known));
    }
    let cover = book_cover(api, &reader, book, which).await?;
    if !found {
        show_on_wall(api, reader.connection.clone(), book, cover.content_type, &cover.bytes).await;
    }
    let mut reply = (StatusCode::OK, Body::from(cover.bytes)).into_response();
    private(reply.headers_mut());
    reply
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(cover.content_type));
    Ok(reply)
}

async fn show_on_wall<S: Services>(
    api: &Arc<Api<S>>,
    connection: String,
    book: &str,
    content_type: &str,
    bytes: &[u8],
) {
    let (b, t, image, assets) = (
        book.to_owned(),
        content_type.to_owned(),
        bytes.to_vec(),
        api.config.assets.clone(),
    );
    let kept = api
        .db(move |store| {
            let connection = store.read(|db| -> wordperch_store::Result<Option<String>> {
                if !wall_on::<S>(db)? || S::LibraryCopies::private(db, &b)? {
                    return Ok(None);
                }
                if S::AccountsReader::active_connection(db)?.is_some() {
                    return Ok(Some(connection));
                }
                let everyones = !in_shared_folders::<S>(db, std::slice::from_ref(&b))?.is_empty();
                Ok(everyones.then(|| FOLDER_WALL.to_owned()))
            })?;
            if let Some(connection) = connection {
                S::LibraryShowcase::new(&assets, &connection)
                    .remember(&b, &t, &image)
                    .map_err(|_| Error::Internal("the cover couldn't be kept on the wall"))?;
            }
            Ok(())
        })
        .await;
    if let Err(e) = kept {
        tracing::debug!(error = %e, "a cover wasn't kept on the sign-in wall");
    }
}

fn wall_on<S: Services>(db: &Connection) -> wordperch_store::Result<bool> {
    Ok(S::AccountsHousehold::setting(db, "sign_in_covers")?.is_some_and(|v| v == "true"))
}

fn in_shared_folders<S: Services>(db: &Connection, books: &[String]) -> wordperch_store::Result<Vec<String>> {
    let mut shared = native::held::<S>(db, &S::Folders::sections(db)?, books)?;
    let mut private = Vec::new();
    for book in &shared {
        if S::LibraryCopies::private(db, book)? {
            private.push(book.clone());
        }
    }
    shared.retain(|book| !private.contains(book));
    Ok(shared)
}

pub(super) struct Wall<C> {
    covers: C,
    pub(super) slots: Vec<i32>,
}

pub(super) fn wall_of<S: Services>(
    db: &Connection,
    assets: &Path,
) -> wordperch_store::Result<Wall<S::LibraryShowcase>> {
    if let Some(connection) = S::AccountsReader::active_connection(db)? {
        let covers = S::LibraryShowcase::new(assets, &connection);
        let slots = covers.slots();
        return Ok(Wall { covers, slots });
    }
    let covers = S::LibraryShowcase::new(assets, FOLDER_WALL);
    let (slots, books): (Vec<i32>, Vec<String>) = covers.books().into_iter().unzip();
    let shared = in_shared_folders::<S>(db, &books)?;
    let shown = slots.into_iter().zip(books).filter(|(_, book)| shared.contains(book));
    Ok(Wall {
        slots: shown.map(|(slot, _)| slot).collect(),
        covers,
    })
}

async fn wall<S: Services>(api: &Arc<Api<S>>) -> Result<Option<Wall<S::LibraryShowcase>>, Stop> {
    if !api.serves_books().await {
        return Ok(None);
    }
    let assets = api.config.assets.clone();
    Ok(api
        .db(move |store| {
            store.read(|db| {
                if wall_on::<S>(db)? {
                    wall_of::<S>(db, &assets).map(Some)
                } else {
                    Ok(None)
                }
            })
        })
        .await?)
}

async fn showcase<S: Services>(api: &Arc<Api<S>>) -> Result<Response, Stop> {
    let slots = wall(api).await?.map_or_else(Vec::new, |wall| wall.slots);
    let name = api
        .db(|store| store.read(|db| S::AccountsHousehold::setting(db, "server_name")))
        .await?
        .unwrap_or_else(|| DEFAULT_NAME.to_owned());
    let covers: Vec<String> = slots.into_iter().map(|s| format!("showcase/{s}")).collect();
    let mut reply = json(StatusCode::OK, &serde_json::json!({ "covers": covers, "name": name }));
    reply
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(reply)
}

async fn showcase_cover<S: Services>(api: &Arc<Api<S>>, slot: &str) -> Result<Response, Stop> {
    let wall = wall(api).await?;
    let slot = wordperch_core::java::number::to_int_or_null(slot);
    let (Some(wall), Some(slot)) = (wall, slot) else {
        return Ok(error(StatusCode::NOT_FOUND, "book_not_found"));
    };
    if !wall.slots.contains(&slot) {
        return Ok(error(StatusCode::NOT_FOUND, "book_not_found"));
    }
    let found = tokio::task::spawn_blocking(move || wall.covers.cover(slot))
        .await
        .map_err(|_| Stop::Fail(Error::Internal("the sign-in wall could not be read")))?;
    let (kind, image) = match found {
        Ok(Some(found)) => found,
        Ok(None) => return Ok(error(StatusCode::NOT_FOUND, "book_not_found")),
        Err(message) => return Ok(internal(&message)),
    };
    let (status, body, kind) = match content_type(&kind) {
        Ok(Some(kind)) => (StatusCode::OK, Body::from(image), kind),
        Ok(None) => return Ok(internal("the cover's type can't be written")),
        Err(message) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Body::from(message),
            HeaderValue::from_static("text/plain; charset=UTF-8"),
        ),
    };
    let mut reply = (status, body).into_response();
    let headers = reply.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=3600"));
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    headers.insert(header::CONTENT_TYPE, kind);
    Ok(reply)
}

fn content_type(text: &str) -> Result<Option<HeaderValue>, String> {
    if let Some(known) = COVER_TYPES.into_iter().find(|t| *t == text) {
        return Ok(Some(HeaderValue::from_static(known)));
    }
    if wordperch_core::utf16::is_blank(text) {
        return Ok(Some(HeaderValue::from_static("*/*")));
    }
    if text.contains([';', ',', '"']) {
        return Ok(None);
    }
    let bad = || format!("Bad Content-Type format: {text}");
    let Some((kind, subtype)) = text.split_once('/') else {
        return if wordperch_core::utf16::trim(text) == "*" {
            Ok(Some(HeaderValue::from_static("*/*")))
        } else {
            Err(bad())
        };
    };
    let (kind, subtype) = (wordperch_core::utf16::trim(kind), wordperch_core::utf16::trim(subtype));
    if kind.is_empty() || subtype.is_empty() || subtype.contains('/') || kind.contains(' ') || subtype.contains(' ') {
        return Err(bad());
    }
    let latin1: Option<Vec<u8>> = format!("{kind}/{subtype}")
        .chars()
        .map(|c| u8::try_from(u32::from(c)).ok())
        .collect();
    Ok(latin1.and_then(|bytes| HeaderValue::from_bytes(&bytes).ok()))
}
