//! A reader's place, reading evidence and chapters in an edition (Kotlin `reading/ReadingRoutes.kt` and
//! `display/DisplayRoutes.kt`): the place a device opens at and its saves, with their preconditions and receipts; a
//! recovery code that carries the place over a library's replacement; how far the reader's confirmed reading reaches
//! and their ranges in a section; and the chapters they completed. Each but the recovery codes and the ranges has
//! its paired-TV twin.
//!
//! Every route first checks the reader may read the edition's book ([`super::book`]). The evidence writer's lease and
//! batches are [`super::writer`]'s, and shared reading with a TV is [`super::shared`]'s.

use std::sync::Arc;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use serde::{Deserialize, Serialize};
use wordperch_accounts::Error;
use wordperch_domain::kotlin;
use wordperch_domain::reading::checkpoint::{self as rules, Checkpoint as Place, CheckpointRequest};
use wordperch_reading::{evidence, position};

use super::Api;
use super::account::{Call, Private, Stop, early, finish, library, ok, token, trusted, untrusted};
use super::book::{checked_edition, in_edition};
use super::catalog::{Reader, reader};
use super::support::{error, private, private_json};

/// One route, by method and path, with its edition. `display` is the paired-TV twin.
#[derive(Debug, Clone)]
pub(super) enum Route {
    Progress {
        display: bool,
        edition: String,
    },
    SaveProgress(String),
    SaveDisplayProgress(String),
    Recovery {
        step: Step,
        edition: String,
    },
    Chapters {
        display: bool,
        edition: String,
    },
    CompleteChapter {
        display: bool,
        edition: String,
    },
    Reach {
        display: bool,
        edition: String,
    },
    Ranges(String),
    /// An edition's stored text (slice 7b).
    Stored(super::edition::Route),
    /// The phone and its TV (slice 7e).
    Tv(super::tv::Route),
    /// The evidence writer's lease and batches (slice 8).
    Writer(super::writer::Route),
    /// Shared reading with a TV (slice 8).
    Shared(super::shared::Route),
    /// Preparing a book and reading its file (M6).
    Files(super::prepare::routes::Route),
}

/// A recovery code's step.
#[derive(Debug, Clone, Copy)]
pub(super) enum Step {
    Export,
    Preview,
    Restore,
}

/// `local` is the path after `/api/v2/`.
pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    if let Some(route) = super::tv::route(method, local) {
        return Some(Route::Tv(route));
    }
    if let Some(route) = super::shared::route(method, local) {
        return Some(Route::Shared(route));
    }
    if let Some(route) = super::prepare::routes::book_route(method, local) {
        return Some(Route::Files(route));
    }
    let (display, rest) = match local.strip_prefix("display/") {
        Some(rest) => (true, rest),
        None => (false, local),
    };
    let (edition, action) = rest.strip_prefix("editions/")?.split_once('/')?;
    let edition = super::segment(edition)?;
    if let Some(route) = super::prepare::routes::edition_route(method, display, &edition, action) {
        return Some(Route::Files(route));
    }
    if let Some(route) = super::edition::route(method, display, &edition, action) {
        return Some(Route::Stored(route));
    }
    if let Some(route) = super::writer::route(method, display, &edition, action) {
        return Some(Route::Writer(route));
    }
    Some(match (method, action) {
        (&Method::GET, "progress") => Route::Progress { display, edition },
        (&Method::PUT, "progress") if display => Route::SaveDisplayProgress(edition),
        (&Method::PUT, "progress") => Route::SaveProgress(edition),
        (&Method::GET, "chapters") => Route::Chapters { display, edition },
        (&Method::POST, "chapters/complete") => Route::CompleteChapter { display, edition },
        (&Method::GET, "read-ranges/reach") => Route::Reach { display, edition },
        (&Method::GET, "read-ranges") if !display => Route::Ranges(edition),
        (&Method::POST, step) if !display => {
            let step = match step.strip_prefix("checkpoint-recovery/")? {
                "export" => Step::Export,
                "preview" => Step::Preview,
                "restore" => Step::Restore,
                _ => return None,
            };
            Route::Recovery { step, edition }
        }
        _ => return None,
    })
}

/// Answers a route, or gives the request back for Kotlin.
pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
    let route = match route {
        Route::Stored(route) => return super::edition::serve(api, request, route).await,
        Route::Tv(route) => return super::tv::serve(api, request, route).await,
        Route::Shared(route) => return super::shared::serve(api, request, route).await,
        Route::Files(route) => return super::prepare::routes::serve(api, request, route).await,
        route => route,
    };
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let (private, result) = match route {
        Route::Progress {
            display: false,
            edition,
        } => (Private::After, progress(api, &call.parts, edition).await),
        Route::Progress { display: true, edition } => (Private::Before, tv_progress(api, &call.parts, edition).await),
        Route::SaveProgress(edition) => (Private::After, save_progress(api, &mut call, edition).await),
        Route::SaveDisplayProgress(edition) => (Private::After, save_tv_progress(api, &mut call, edition).await),
        Route::Recovery { step, edition } => (Private::Before, recovery(api, &mut call, step, edition).await),
        Route::Chapters { display, edition } => (Private::Before, chapters(api, &call.parts, display, edition).await),
        Route::CompleteChapter { display, edition } => {
            (Private::Before, complete(api, &mut call, display, edition).await)
        }
        Route::Reach { display, edition } => (Private::Before, reach(api, &call.parts, display, edition).await),
        Route::Ranges(edition) => (Private::Before, ranges(api, &call.parts, edition).await),
        Route::Writer(route) => {
            let private = if route.private_before() {
                Private::Before
            } else {
                Private::After
            };
            (private, super::writer::serve(api, &mut call, route).await)
        }
        // Served above.
        Route::Stored(_) | Route::Tv(_) | Route::Shared(_) | Route::Files(_) => return Err(call.back()),
    };
    finish(call, private, result)
}

/// A place as the API writes it (`Checkpoint`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Checkpoint {
    href: String,
    offset: i32,
    revision: i32,
    saved_by: Option<String>,
    saved_at: Option<i64>,
}

impl From<Place> for Checkpoint {
    fn from(place: Place) -> Self {
        Self {
            href: place.href,
            offset: place.offset,
            revision: place.revision,
            saved_by: place.saved_by,
            saved_at: place.saved_at,
        }
    }
}

/// `etag(revision)`.
fn etag(revision: i32) -> HeaderValue {
    HeaderValue::from_str(&format!("\"{revision}\"")).unwrap_or_else(|_| HeaderValue::from_static("\"0\""))
}

/// A private reply with no body.
pub(super) fn private_no_content() -> Response {
    let mut reply = StatusCode::NO_CONTENT.into_response();
    private(reply.headers_mut());
    reply
}

/// The reader (or a TV's) a request signs in, as `grant(token)` or `displayGrant(token)` find them.
pub(super) async fn signed_in(api: &Arc<Api>, parts: &Parts, display: bool, early_token: bool) -> Result<Reader, Stop> {
    let token = token(api, parts, display).await;
    let token = if early_token { early(token)? } else { token? };
    reader(api, token, display).await
}

/// `GET /editions/{edition}/progress`: where the reader's device opens the edition, with Kavita's own reader's place
/// read in the same check (`readCheckpoint`). Private only once the place is known.
async fn progress(api: &Arc<Api>, parts: &Parts, edition: String) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, false, false).await?;
    let opened = checked_edition(api, &reader, &edition, true).await?;
    let connection = reader.connection.clone();
    let place = in_edition(api, &reader, move |db, user, _| {
        position::opening(db, user, &edition, &connection, opened.live.as_ref())
    })
    .await?;
    Ok(match place {
        None => private_no_content(),
        Some(place) => {
            let revision = place.revision;
            let mut reply = ok(&Checkpoint::from(place));
            reply.headers_mut().insert(header::ETAG, etag(revision));
            reply
        }
    })
}

/// `GET /display/editions/{edition}/progress`: the reader's own place, for a TV that has the edition open.
async fn tv_progress(api: &Arc<Api>, parts: &Parts, edition: String) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, true, true).await?;
    checked_edition(api, &reader, &edition, false).await?;
    let place = in_edition(api, &reader, move |db, user, _| {
        position::checkpoint(db, user, &edition)
    })
    .await?;
    Ok(place.map_or_else(private_no_content, |place| ok(&Checkpoint::from(place))))
}

/// A progress save's body (`CheckpointRequest`), read as strictly as Kotlin's `Json` reads it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveBody {
    href: String,
    offset: i32,
    #[serde(default)]
    device: Option<String>,
}

/// A header's first value as text; `Err` for one that isn't, which Ktor reads in its own way.
fn header_text<'a>(parts: &'a Parts, name: &str) -> Result<Option<&'a str>, Stop> {
    parts
        .headers
        .get(name)
        .map(|v| v.to_str().map_err(|_| Stop::Forward))
        .transpose()
}

/// `PUT /editions/{edition}/progress`: saves the reader's place once the device's revision is still current, with a
/// receipt for its `Idempotency-Key`. Each refusal before the save is private once; so are the save's own.
async fn save_progress(api: &Arc<Api>, call: &mut Call, edition: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    library(api).await?;
    let operation = header_text(&call.parts, "Idempotency-Key")?;
    let principal = header_text(&call.parts, "WordPerch-Reader")?;
    let expected = rules::preconditions(
        header_text(&call.parts, header::IF_MATCH.as_str())?,
        header_text(&call.parts, header::IF_NONE_MATCH.as_str())?,
        operation,
        principal,
    );
    let (Some(expected), Some(operation), Some(principal)) = (expected, operation, principal) else {
        return Err(Stop::Reply(error(
            StatusCode::PRECONDITION_REQUIRED,
            "checkpoint_preconditions",
        )));
    };
    let (operation, principal) = (operation.to_owned(), principal.to_owned());
    let body: SaveBody = call.json(2048).await?;
    let reader = signed_in(api, &call.parts, false, false).await?;
    if reader.grant.id != principal {
        return Err(Stop::Fail(Error::Failure("checkpoint_reader_changed")));
    }
    checked_edition(api, &reader, &edition, false).await?;
    let request = CheckpointRequest {
        href: body.href,
        offset: body.offset,
        device: body.device,
    };
    let saved = in_edition(api, &reader, move |db, user, _| {
        position::save(db, user, &edition, &operation, expected, &request)
    })
    .await?;
    Ok(saved_reply(saved))
}

/// What a save did, as `PUT /progress` answers it.
fn saved_reply(saved: position::Saved) -> Response {
    #[derive(Serialize)]
    struct Stale {
        code: &'static str,
        current: Option<Checkpoint>,
    }
    match saved {
        position::Saved::Saved(place) => {
            let revision = place.revision;
            let mut reply = ok(&Checkpoint::from(place));
            reply.headers_mut().insert(header::ETAG, etag(revision));
            reply
        }
        position::Saved::Stale(current) => {
            let tag = current.as_ref().map(|c| etag(c.revision));
            let stale = Stale {
                code: "checkpoint_changed",
                current: current.map(Checkpoint::from),
            };
            let mut reply = private_json(StatusCode::PRECONDITION_FAILED, &stale);
            if let Some(tag) = tag {
                reply.headers_mut().insert(header::ETAG, tag);
            }
            reply
        }
        position::Saved::Conflict => {
            // `privateResponse()` and then `call.error`, which makes the reply private again.
            let mut reply = error(StatusCode::CONFLICT, "operation_reused");
            private(reply.headers_mut());
            reply
        }
    }
}

/// A TV's save (`DisplayProgressSave`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TvSave {
    href: String,
    offset: i32,
    #[serde(default)]
    expected_revision: Option<i32>,
}

/// What a TV's save did (`DisplaySaveReply`).
#[derive(Serialize)]
struct TvSaved {
    saved: bool,
    checkpoint: Checkpoint,
}

/// `PUT /display/editions/{edition}/progress`: where the TV is, under the TV's own name (`saveDisplayProgress`).
async fn save_tv_progress(api: &Arc<Api>, call: &mut Call, edition: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = token(api, &call.parts, true).await?;
    let save: TvSave = call.json(2048).await?;
    let reader = reader(api, token, true).await?;
    let device = reader.device.clone();
    checked_edition(api, &reader, &edition, false).await?;
    let (saved, place) = in_edition(api, &reader, move |db, user, _| {
        let name: Option<String> = match device {
            Some(id) => {
                use rusqlite::OptionalExtension as _;
                db.query_row("SELECT name FROM display_device WHERE id=?", [id], |r| r.get(0))
                    .optional()?
                    .flatten()
            }
            None => None,
        };
        let label = rules::device_label(name.as_deref());
        position::save_tv(
            db,
            user,
            &edition,
            &save.href,
            save.offset,
            save.expected_revision,
            label.as_deref(),
        )
    })
    .await?;
    Ok(ok(&TvSaved {
        saved,
        checkpoint: place.into(),
    }))
}

/// A recovery code a reader sends (`CheckpointRecoveryInput`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecoveryBody {
    code: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RecoveryCode {
    code: String,
    expires_at: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RecoveryPreview {
    source_generation: i32,
    href: String,
    offset: i32,
}

/// `POST /editions/{edition}/checkpoint-recovery/{export|preview|restore}`.
async fn recovery(api: &Arc<Api>, call: &mut Call, step: Step, edition: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    early(library(api).await)?;
    let code = match step {
        Step::Export => None,
        Step::Preview | Step::Restore => {
            let body: RecoveryBody = call.json(2048).await?;
            if !wordperch_accounts::token_shaped(&body.code) {
                return early(Err(Stop::Fail(Error::Failure("invalid_checkpoint_recovery"))));
            }
            Some(body.code)
        }
    };
    let reader = signed_in(api, &call.parts, false, true).await?;
    checked_edition(api, &reader, &edition, false).await?;
    let code = code.unwrap_or_default();
    in_edition(api, &reader, move |db, user, now| {
        Ok(match step {
            Step::Export => {
                let fresh = wordperch_crypto::tokens::secret_token().map_err(|e| Error::Random(e.to_string()))?;
                let made = position::export_recovery(db, user, &edition, &fresh, &wordperch_accounts::uuid()?, now)?;
                ok(&RecoveryCode {
                    code: made.code,
                    expires_at: made.expires_at,
                })
            }
            Step::Preview => {
                let preview = position::preview_recovery(db, user, &edition, &code, now)?;
                ok(&RecoveryPreview {
                    source_generation: preview.source_generation,
                    href: preview.href,
                    offset: preview.offset,
                })
            }
            Step::Restore => ok(&Checkpoint::from(position::restore_recovery(
                db, user, &edition, &code, now,
            )?)),
        })
    })
    .await
}

#[derive(Serialize)]
struct Completed {
    href: String,
    at: i64,
    mode: String,
}

#[derive(Serialize)]
struct CompletedChapters {
    chapters: Vec<Completed>,
}

fn completed(chapters: Vec<wordperch_domain::reading::chapters::CompletedChapter>) -> Response {
    ok(&CompletedChapters {
        chapters: chapters
            .into_iter()
            .map(|c| Completed {
                href: c.href,
                at: c.at,
                mode: c.mode,
            })
            .collect(),
    })
}

/// `GET /editions/{edition}/chapters` and its TV twin: the chapters the reader completed.
async fn chapters(api: &Arc<Api>, parts: &Parts, display: bool, edition: String) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display, true).await?;
    checked_edition(api, &reader, &edition, false).await?;
    let done = in_edition(api, &reader, move |db, user, _| {
        evidence::completed_chapters(db, user, &edition)
    })
    .await?;
    Ok(completed(done))
}

/// A chapter a reader says they completed (`ChapterCompleteInput`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CompleteBody {
    href: String,
    mode: String,
}

/// `POST /editions/{edition}/chapters/complete` and its TV twin, where the mode is always `tv`.
async fn complete(api: &Arc<Api>, call: &mut Call, display: bool, edition: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = early(token(api, &call.parts, display).await)?;
    let body: CompleteBody = call.json(2048).await?;
    let reader = reader(api, token, display).await?;
    checked_edition(api, &reader, &edition, false).await?;
    let mode = if display { "tv".to_owned() } else { body.mode };
    let done = in_edition(api, &reader, move |db, user, now| {
        evidence::complete_chapter(db, user, &edition, &body.href, &mode, now)
    })
    .await?;
    Ok(completed(done))
}

#[derive(Serialize)]
struct Reach {
    href: Option<String>,
    offset: i32,
    done: bool,
}

/// `GET /editions/{edition}/read-ranges/reach` and its TV twin: how far the reader's gap-free reading reaches.
async fn reach(api: &Arc<Api>, parts: &Parts, display: bool, edition: String) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display, true).await?;
    checked_edition(api, &reader, &edition, false).await?;
    let view = in_edition(api, &reader, move |db, user, _| evidence::reach(db, user, &edition)).await?;
    Ok(ok(&Reach {
        href: view.href,
        offset: view.offset,
        done: view.done,
    }))
}

/// The `href` query parameter as Ktor reads it; a query it would read in its own way goes to Kotlin.
pub(super) fn href(parts: &Parts) -> Result<Option<String>, Stop> {
    param(parts, "href")
}

/// The first query parameter `wanted` as Ktor reads it; a query it would read in its own way goes to Kotlin.
pub(super) fn param(parts: &Parts, wanted: &str) -> Result<Option<String>, Stop> {
    let mut found = None;
    for pair in parts
        .uri
        .query()
        .unwrap_or_default()
        .split('&')
        .filter(|p| !p.is_empty())
    {
        let (name, value) = pair.split_once('=').ok_or(Stop::Forward)?;
        let decode = |raw: &str| {
            percent_encoding::percent_decode_str(&raw.replace('+', " "))
                .decode_utf8()
                .map(std::borrow::Cow::into_owned)
                .map_err(|_| Stop::Forward)
        };
        if decode(name)? == wanted && found.is_none() {
            found = Some(decode(value)?);
        }
    }
    Ok(found)
}

#[derive(Serialize)]
struct Ranges {
    ranges: Vec<Range>,
}

#[derive(Serialize)]
struct Range {
    href: String,
    start: i32,
    end: i32,
}

/// `GET /editions/{edition}/read-ranges?href=`: the reader's confirmed ranges in one section (`getReadingEvidence`).
async fn ranges(api: &Arc<Api>, parts: &Parts, edition: String) -> Result<Response, Stop> {
    early(library(api).await)?;
    let href = href(parts)?
        .filter(|h| (1..=1024).contains(&kotlin::utf16_len(h)))
        .ok_or(Stop::Fail(Error::Failure("invalid_anchor")));
    let href = early(href)?;
    let reader = signed_in(api, parts, false, true).await?;
    checked_edition(api, &reader, &edition, false).await?;
    let found = in_edition(api, &reader, move |db, user, _| {
        evidence::ranges_in(db, user, &edition, &href)
    })
    .await?;
    Ok(ok(&Ranges {
        ranges: found
            .into_iter()
            .map(|r| Range {
                href: r.href,
                start: r.start,
                end: r.end,
            })
            .collect(),
    }))
}
