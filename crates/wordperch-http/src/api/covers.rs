//! A book's cover and the sign-in wall (Kotlin `content/CatalogRoutes.kt` `GET /books/{id}/cover`,
//! `display/DisplayRoutes.kt` `GET /display/covers/{id}` and `admin/AdminRoutes.kt` `GET /showcase` and
//! `GET /showcase/{slot}`).
//!
//! A cover is Kavita's own bytes and type, passed on unchanged once the reader may open the book ([`book_cover`]):
//! nothing is resized, cached or given an `ETag`. Each cover a reader opens may go on the wall
//! ([`wordperch_library::showcase`]), unless the owner turned the wall off.
//!
//! **One process writes the wall (N5-1).** Kotlin's `Showcase` kept its index in memory, so two writers could take
//! the same slot or drop each other's entries. While Rust answers these routes, the Kotlin child runs with
//! `sign-in-wall` in `WORDPERCH_KOTLIN_OFF` and never records a cover, and the front door records every cover either
//! server serves: its own, and the ones it passes to Kotlin (an API key, a borrowed book) once Kotlin's reply is in
//! ([`Api::forwarded_cover`]). Both servers read the wall from its files on every request, so Kotlin's own reads of
//! it (Admin's count of covers, a wall request with an API key) see what Rust wrote at once.

use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use rusqlite::{Connection, OptionalExtension as _};
use wordperch_accounts::{Error, reader as accounts};
use wordperch_kavita::{COVER_TYPES, MAX_COVER};
use wordperch_library::showcase::Showcase;

use super::Api;
use super::account::{Call, Private, Stop, finish, token};
use super::book::book_cover;
use super::catalog::reader;
use super::support::{error, internal, json, private};

/// `ServerSettings.DEFAULT_SERVER_NAME`.
const DEFAULT_NAME: &str = "Home Library";

/// One route, by path.
#[derive(Debug, Clone)]
pub(super) enum Route {
    /// `GET /books/{id}/cover`, or with `display` a TV's `GET /display/covers/{id}`.
    Cover {
        display: bool,
        book: String,
    },
    Showcase,
    ShowcaseCover(String),
}

/// `local` is the path after `/api/v2/`.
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

/// A cover route's book.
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

/// Answers a route, or gives the request back for Kotlin.
pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let call = Call { parts, body };
    let result = match route {
        Route::Cover { display, book } => cover(api, &call.parts, display, &book).await,
        Route::Showcase => showcase(api).await,
        Route::ShowcaseCover(slot) => showcase_cover(api, &slot).await,
    };
    // A cover is made private only once Kavita answered, so each refusal carries the private headers once.
    finish(call, Private::After, result)
}

/// `GET /books/{id}/cover` and the TV's twin: the library and the cookie, the reader (a session renewed), the book's
/// access check and Kavita's cover, then the wall, then the private reply in Kavita's type.
async fn cover(api: &Arc<Api>, parts: &Parts, display: bool, book: &str) -> Result<Response, Stop> {
    let token = token(api, parts, display).await?;
    let reader = reader(api, token, display).await?;
    let cover = book_cover(api, &reader, book).await?;
    show_on_wall(
        api,
        Some(reader.connection.clone()),
        book,
        cover.content_type,
        &cover.bytes,
    )
    .await;
    let mut reply = (StatusCode::OK, Body::from(cover.bytes)).into_response();
    private(reply.headers_mut());
    reply
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(cover.content_type));
    Ok(reply)
}

/// `showOnWall`: keeps an opened cover on the wall of the active library unless the owner turned the wall off. It
/// never fails the cover.
async fn show_on_wall(api: &Arc<Api>, connection: Option<String>, book: &str, content_type: &str, bytes: &[u8]) {
    let (b, t, image, assets) = (
        book.to_owned(),
        content_type.to_owned(),
        bytes.to_vec(),
        api.config.assets.clone(),
    );
    let kept = api
        .db(move |store| {
            let connection = store.read(|db| -> wordperch_accounts::Result<Option<String>> {
                if !wall_on(db)? {
                    return Ok(None);
                }
                Ok(match connection {
                    Some(connection) => Some(connection),
                    None => accounts::active_connection(db)?,
                })
            })?;
            if let Some(connection) = connection {
                Showcase::new(&assets, &connection)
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

/// `ServerSettings.signInCovers`: on unless the owner stored `false` (`toBooleanStrictOrNull() ?: true`).
fn wall_on(db: &Connection) -> wordperch_accounts::Result<bool> {
    Ok(setting(db, "sign_in_covers")?.is_none_or(|v| v != "false"))
}

fn setting(db: &Connection, name: &str) -> wordperch_accounts::Result<Option<String>> {
    Ok(db
        .query_row("SELECT value FROM server_setting WHERE name=?", [name], |r| r.get(0))
        .optional()?)
}

/// The wall of the library Kotlin serves, when the owner leaves it on: `None` while Kotlin serves none.
async fn wall(api: &Arc<Api>) -> Result<Option<Showcase>, Stop> {
    match api.library_served().await {
        None => return Err(Stop::Forward),
        Some(false) => return Ok(None),
        Some(true) => {}
    }
    let assets = api.config.assets.clone();
    Ok(api
        .db(move |store| {
            store.read(|db| -> wordperch_accounts::Result<Option<Showcase>> {
                if !wall_on(db)? {
                    return Ok(None);
                }
                Ok(accounts::active_connection(db)?.map(|c| Showcase::new(&assets, &c)))
            })
        })
        .await?)
}

/// `GET /showcase`: the wall's slots, empty while no library is served or the owner turned the wall off, with the
/// server's name. Never private, never cached.
async fn showcase(api: &Arc<Api>) -> Result<Response, Stop> {
    let slots = match wall(api).await? {
        Some(wall) => tokio::task::spawn_blocking(move || wall.slots())
            .await
            .map_err(|_| Stop::Forward)?,
        None => Vec::new(),
    };
    let name = api
        .db(|store| store.read(|db| setting(db, "server_name")))
        .await?
        .unwrap_or_else(|| DEFAULT_NAME.to_owned());
    let covers: Vec<String> = slots.into_iter().map(|s| format!("showcase/{s}")).collect();
    let mut reply = json(StatusCode::OK, &serde_json::json!({ "covers": covers, "name": name }));
    reply
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(reply)
}

/// `GET /showcase/{slot}`: one cover of the wall, cached for an hour, or 404 `book_not_found`. A file the wall lists
/// but can't be read is Kotlin's uncaught exception: 500 with its message.
async fn showcase_cover(api: &Arc<Api>, slot: &str) -> Result<Response, Stop> {
    let wall = wall(api).await?;
    let (Some(wall), Some(slot)) = (wall, wordperch_domain::java::number::to_int_or_null(slot)) else {
        return Ok(error(StatusCode::NOT_FOUND, "book_not_found"));
    };
    let found = tokio::task::spawn_blocking(move || wall.cover(slot))
        .await
        .map_err(|_| {
            Stop::Fail(wordperch_accounts::Error::Internal(
                "the sign-in wall could not be read",
            ))
        })?;
    let (kind, image) = match found {
        Ok(Some(found)) => found,
        Ok(None) => return Ok(error(StatusCode::NOT_FOUND, "book_not_found")),
        Err(message) => return Ok(internal(&message)),
    };
    // Kotlin sets the cache headers before `ContentType.parse`, so its 500 for a malformed type carries them too.
    let (status, body, kind) = match content_type(&kind) {
        Ok(Some(kind)) => (StatusCode::OK, Body::from(image), kind),
        Ok(None) => return Err(Stop::Forward),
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

/// A type file's text as Ktor's `ContentType.parse` reads it and writes it back: blank is `*/*`, a `type/subtype`
/// is trimmed, and a malformed one fails with its message. `Ok(None)` for one with parameters, a list or quotes,
/// which no server writes and Rust doesn't parse, or with a character Netty can't write as it is.
fn content_type(text: &str) -> Result<Option<HeaderValue>, String> {
    if let Some(known) = COVER_TYPES.into_iter().find(|t| *t == text) {
        return Ok(Some(HeaderValue::from_static(known)));
    }
    if wordperch_domain::kotlin::is_blank(text) {
        return Ok(Some(HeaderValue::from_static("*/*")));
    }
    if text.contains([';', ',', '"']) {
        return Ok(None);
    }
    let bad = || format!("Bad Content-Type format: {text}");
    let Some((kind, subtype)) = text.split_once('/') else {
        return if wordperch_domain::kotlin::trim(text) == "*" {
            Ok(Some(HeaderValue::from_static("*/*")))
        } else {
            Err(bad())
        };
    };
    let (kind, subtype) = (
        wordperch_domain::kotlin::trim(kind),
        wordperch_domain::kotlin::trim(subtype),
    );
    if kind.is_empty() || subtype.is_empty() || subtype.contains('/') || kind.contains(' ') || subtype.contains(' ') {
        return Err(bad());
    }
    // Netty writes each character as one ISO-8859-1 byte.
    let latin1: Option<Vec<u8>> = format!("{kind}/{subtype}")
        .chars()
        .map(|c| u8::try_from(u32::from(c)).ok())
        .collect();
    Ok(latin1.and_then(|bytes| HeaderValue::from_bytes(&bytes).ok()))
}

impl Api {
    /// The book of a cover request Kotlin is about to answer (with an API key, for a borrowed book, or whatever Rust
    /// gave back), so the front door can put the cover Kotlin serves on the wall ([`Api::keep_forwarded_cover`]).
    pub(crate) fn forwarded_cover(&self, request: &Request) -> Option<String> {
        if request.method() != Method::GET {
            return None;
        }
        let local = request
            .uri()
            .path()
            .strip_prefix(self.base.as_str())?
            .strip_prefix("/api/v2/")?;
        match cover_of(local)? {
            Route::Cover { book, .. } => Some(book),
            _ => None,
        }
    }

    /// Kotlin's reply to a cover request, passed on unchanged once a cover it served is on the wall: a 200 with one of
    /// Kavita's image types and at most 2 MiB, as Kotlin's `showOnWall` would have kept it. Anything else streams
    /// through untouched.
    pub(crate) async fn keep_forwarded_cover(self: &Arc<Self>, book: &str, reply: Response) -> Response {
        let kind = reply
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| COVER_TYPES.into_iter().find(|t| t.as_bytes() == v.as_bytes()));
        let length = reply
            .headers()
            .get(header::CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<usize>().ok());
        let (Some(kind), Some(length)) = (kind, length) else {
            return reply;
        };
        if reply.status() != StatusCode::OK || length > MAX_COVER {
            return reply;
        }
        let (parts, body) = reply.into_parts();
        let Ok(bytes) = to_bytes(body, MAX_COVER).await else {
            return crate::proxy::unavailable();
        };
        show_on_wall(self, None, book, kind, &bytes).await;
        Response::from_parts(parts, Body::from(bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(method: &Method, local: &str) -> Option<String> {
        route(method, local).map(|r| format!("{r:?}"))
    }

    #[test]
    fn names_the_cover_and_wall_routes() {
        let get = Method::GET;
        assert_eq!(
            parsed(&get, "books/b%201/cover").as_deref(),
            Some(r#"Cover { display: false, book: "b 1" }"#)
        );
        assert_eq!(
            parsed(&get, "display/covers/b1").as_deref(),
            Some(r#"Cover { display: true, book: "b1" }"#)
        );
        assert_eq!(parsed(&get, "showcase").as_deref(), Some("Showcase"));
        assert_eq!(parsed(&get, "showcase/%2B3").as_deref(), Some(r#"ShowcaseCover("+3")"#));
        for other in [
            "books/b1/covers",
            "books//cover",
            "showcase/",
            "showcase/1/2",
            "display/covers/a/b",
        ] {
            assert_eq!(parsed(&get, other), None, "{other}");
        }
        assert_eq!(parsed(&Method::HEAD, "showcase"), None);
        assert_eq!(parsed(&Method::POST, "books/b1/cover"), None);
    }

    #[test]
    fn reads_a_type_file_as_ktor_does() {
        // Recorded from Kotlin's `GET /showcase/{slot}` (M10 slice S3c).
        for (text, written) in [
            ("image/png", "image/png"),
            ("IMAGE/PNG", "IMAGE/PNG"),
            ("", "*/*"),
            (" * ", "*/*"),
            ("image /png", "image/png"),
            ("\timage/png\t", "image/png"),
            ("\u{a0}image/png", "image/png"),
        ] {
            let value = content_type(text).unwrap().unwrap();
            assert_eq!(value.as_bytes(), written.as_bytes(), "{text:?}");
        }
        assert_eq!(content_type("é/x").unwrap().unwrap().as_bytes(), b"\xe9/x");
        for bad in ["garbage", "/png", "image/", "image/p ng", "a/b/c"] {
            assert_eq!(content_type(bad), Err(format!("Bad Content-Type format: {bad}")));
        }
        assert_eq!(content_type("image/png; q=1"), Ok(None));
    }
}
