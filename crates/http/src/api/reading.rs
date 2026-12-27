use std::sync::Arc;
use wordperch_accounts_api::Common as _;
use wordperch_accounts_api::devices::Devices as _;
use wordperch_accounts_api::display::Display as _;
use wordperch_reading_api::evidence::Evidence as _;
use wordperch_reading_api::position::Position as _;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use serde::{Deserialize, Serialize};
use wordperch_core::reading::checkpoint::{self as rules, Checkpoint as Place, CheckpointRequest};
use wordperch_core::utf16;
use wordperch_library_api::catalog::states::LivePlace;
use wordperch_reading_api::position;
use wordperch_store::Error;

use super::account::{Call, Private, Stop, early, finish, library, ok, token, trusted, untrusted};
use super::book::{checked_edition, in_edition};
use super::catalog::{Reader, reader};
use super::support::{error, private, private_json};
use super::{Api, key_limit, starts};
use crate::Services;

mod offer;
use offer::{LibraryPlace, library_offer};

#[derive(Debug, Clone)]
pub(super) enum Route {
    Progress { display: bool, edition: String },
    SaveProgress(String),
    SaveDisplayProgress(String),
    Recovery { step: Step, edition: String },
    Chapters { display: bool, edition: String },
    CompleteChapter { display: bool, edition: String },
    Reach { display: bool, edition: String },
    Ranges(String),
    Stored(super::edition::Route),
    Tv(super::tv::Route),
    Writer(super::writer::Route),
    Shared(super::shared::Route),
    Files(super::prepare::routes::Route),
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Step {
    Export,
    Preview,
    Restore,
}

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

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let route = match route {
        Route::Stored(route) => return super::edition::serve(api, request, route).await,
        Route::Tv(route) => return super::tv::serve(api, request, route).await,
        Route::Shared(route) => return super::shared::serve(api, request, route).await,
        Route::Files(route) => return super::prepare::routes::serve(api, request, route).await,
        route @ (Route::Progress { .. }
        | Route::SaveProgress(_)
        | Route::SaveDisplayProgress(_)
        | Route::Recovery { .. }
        | Route::Chapters { .. }
        | Route::CompleteChapter { .. }
        | Route::Reach { .. }
        | Route::Ranges(_)
        | Route::Writer(_)) => route,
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
        Route::Stored(_) | Route::Tv(_) | Route::Shared(_) | Route::Files(_) => {
            (Private::After, Err(super::account::misrouted()))
        }
    };
    Ok(finish(private, result))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Checkpoint {
    href: String,
    offset: i32,
    revision: i32,
    saved_by: Option<String>,
    saved_at: Option<i64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    estimate: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    library: Option<LibraryPlace>,
}

impl From<Place> for Checkpoint {
    fn from(place: Place) -> Self {
        Self {
            href: place.href,
            offset: place.offset,
            revision: place.revision,
            saved_by: place.saved_by,
            saved_at: place.saved_at,
            estimate: false,
            library: None,
        }
    }
}

fn etag(revision: i32) -> HeaderValue {
    HeaderValue::from_str(&format!("\"{revision}\"")).unwrap_or_else(|_| HeaderValue::from_static("\"0\""))
}

pub(super) fn private_no_content() -> Response {
    let mut reply = StatusCode::NO_CONTENT.into_response();
    private(reply.headers_mut());
    reply
}

pub(super) async fn signed_in<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    early_token: bool,
) -> Result<Reader, Stop> {
    let token = token(api, parts, display).await;
    let token = if early_token { early(token)? } else { token? };
    reader(api, token, display).await
}

async fn progress<S: Services>(api: &Arc<Api<S>>, parts: &Parts, edition: String) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, false, false).await?;
    let opened = checked_edition(api, &reader, &edition, true).await?;
    let connection = opened.connection;
    let asked = edition.clone();
    let limit = key_limit::of_request(api, parts).await?;
    let (opening, began) = in_edition(api, &reader, move |db, user, _| {
        let live = opened.live.as_ref().map(|place| LivePlace {
            connection: &connection,
            place,
        });
        let opening = S::ReadingPosition::opening(db, user, &asked, live, limit.view())?;
        Ok((opening, S::ReadingPosition::began(db, user, &asked)?))
    })
    .await?;
    let reply = match opening {
        None => private_no_content(),
        Some(opening) => {
            let revision = opening.place.revision;
            let mut place = Checkpoint::from(opening.place);
            place.estimate = opening.estimate;
            place.library = match opening.library {
                Some(offer) => Some(library_offer(api, edition, offer).await),
                None => None,
            };
            let mut reply = ok(&place);
            reply.headers_mut().insert(header::ETAG, etag(revision));
            reply
        }
    };
    Ok(starts::told(reply, began))
}

async fn tv_progress<S: Services>(api: &Arc<Api<S>>, parts: &Parts, edition: String) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, true, true).await?;
    checked_edition(api, &reader, &edition, false).await?;
    let (place, began) = in_edition(api, &reader, move |db, user, _| {
        let place = S::ReadingPosition::checkpoint(db, user, &edition)?;
        Ok((place, S::ReadingPosition::began(db, user, &edition)?))
    })
    .await?;
    let reply = place.map_or_else(private_no_content, |place| ok(&Checkpoint::from(place)));
    Ok(starts::told(reply, began))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveBody {
    href: String,
    offset: i32,
    #[serde(default)]
    device: Option<String>,
}

fn header_text(parts: &Parts, name: &str) -> Option<String> {
    super::support::header(&parts.headers, name)
}

async fn save_progress<S: Services>(api: &Arc<Api<S>>, call: &mut Call, edition: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    library(api).await?;
    let operation = header_text(&call.parts, "Idempotency-Key");
    let principal = header_text(&call.parts, "WordPerch-Reader");
    let expected = rules::preconditions(
        header_text(&call.parts, header::IF_MATCH.as_str()).as_deref(),
        header_text(&call.parts, header::IF_NONE_MATCH.as_str()).as_deref(),
        operation.as_deref(),
        principal.as_deref(),
    );
    let (Some(expected), Some(operation), Some(principal)) = (expected, operation, principal) else {
        return Err(Stop::Reply(error(
            StatusCode::PRECONDITION_REQUIRED,
            "checkpoint_preconditions",
        )));
    };
    let body: SaveBody = call.json(2048, "invalid_checkpoint").await?;
    let reader = signed_in(api, &call.parts, false, false).await?;
    if reader.grant.id != principal {
        return Err(Stop::Fail(Error::Failure("checkpoint_reader_changed")));
    }
    checked_edition(api, &reader, &edition, false).await?;
    let session = reader.grant.digest;
    let reading = starts::asked(&call.parts);
    let (saved, began) = in_edition(api, &reader, move |db, user, _| {
        let request = CheckpointRequest {
            href: body.href,
            offset: body.offset,
            device: match body.device {
                Some(name) => Some(name),
                None => S::AccountsDevices::name_of(db, &session)?,
            },
            reading,
        };
        let saved = S::ReadingPosition::save(db, user, &edition, &operation, expected, &request)?;
        Ok((saved, S::ReadingPosition::began(db, user, &edition)?))
    })
    .await?;
    Ok(starts::told(saved_reply(saved), began))
}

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
            let mut reply = error(StatusCode::CONFLICT, "operation_reused");
            private(reply.headers_mut());
            reply
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TvSave {
    href: String,
    offset: i32,
    #[serde(default)]
    expected_revision: Option<i32>,
}

#[derive(Serialize)]
struct TvSaved {
    saved: bool,
    checkpoint: Checkpoint,
}

async fn save_tv_progress<S: Services>(api: &Arc<Api<S>>, call: &mut Call, edition: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = token(api, &call.parts, true).await?;
    let save: TvSave = call.json(2048, "invalid_display_request").await?;
    let reader = reader(api, token, true).await?;
    let device = reader.device.clone();
    checked_edition(api, &reader, &edition, false).await?;
    let reading = starts::asked(&call.parts);
    let (saved, place, began) = in_edition(api, &reader, move |db, user, _| {
        let name: Option<String> = match device {
            Some(id) => S::AccountsDisplay::device_name(db, &id)?,
            None => None,
        };
        let label = rules::device_label(name.as_deref());
        let place = position::TvSave {
            href: &save.href,
            offset: save.offset,
            expected_revision: save.expected_revision,
            saved_by: label.as_deref(),
            reading,
        };
        let (saved, place) = S::ReadingPosition::save_tv(db, user, &edition, place)?;
        Ok((saved, place, S::ReadingPosition::began(db, user, &edition)?))
    })
    .await?;
    let reply = ok(&TvSaved {
        saved,
        checkpoint: place.into(),
    });
    Ok(starts::told(reply, began))
}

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

async fn recovery<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    step: Step,
    edition: String,
) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    early(library(api).await)?;
    let code = match step {
        Step::Export => None,
        Step::Preview | Step::Restore => {
            let body: RecoveryBody = call.json(2048, "invalid_checkpoint_recovery").await?;
            if !S::Accounts::token_shaped(&body.code) {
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
                let made =
                    S::ReadingPosition::export_recovery(db, user, &edition, &fresh, &wordperch_store::uuid()?, now)?;
                ok(&RecoveryCode {
                    code: made.code,
                    expires_at: made.expires_at,
                })
            }
            Step::Preview => {
                let preview = S::ReadingPosition::preview_recovery(db, user, &edition, &code, now)?;
                ok(&RecoveryPreview {
                    source_generation: preview.source_generation,
                    href: preview.href,
                    offset: preview.offset,
                })
            }
            Step::Restore => ok(&Checkpoint::from(S::ReadingPosition::restore_recovery(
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

fn completed(chapters: Vec<wordperch_core::reading::chapters::CompletedChapter>) -> Response {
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

async fn chapters<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    edition: String,
) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display, true).await?;
    checked_edition(api, &reader, &edition, false).await?;
    let done = in_edition(api, &reader, move |db, user, _| {
        S::ReadingEvidence::completed_chapters(db, user, &edition)
    })
    .await?;
    Ok(completed(done))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CompleteBody {
    href: String,
    mode: String,
}

async fn complete<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    display: bool,
    edition: String,
) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = early(token(api, &call.parts, display).await)?;
    let body: CompleteBody = call.json(2048, "invalid_completion").await?;
    let reader = reader(api, token, display).await?;
    checked_edition(api, &reader, &edition, false).await?;
    let mode = if display { "tv".to_owned() } else { body.mode };
    let done = in_edition(api, &reader, move |db, user, now| {
        S::ReadingEvidence::complete_chapter(db, user, &edition, &body.href, &mode, now)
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

async fn reach<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    edition: String,
) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display, true).await?;
    checked_edition(api, &reader, &edition, false).await?;
    let view = in_edition(api, &reader, move |db, user, _| {
        S::ReadingEvidence::reach(db, user, &edition)
    })
    .await?;
    Ok(ok(&Reach {
        href: view.href,
        offset: view.offset,
        done: view.done,
    }))
}

pub(super) fn href(parts: &Parts) -> Option<String> {
    param(parts, "href")
}

pub(super) fn param(parts: &Parts, wanted: &str) -> Option<String> {
    super::support::query(&parts.uri, wanted)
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

async fn ranges<S: Services>(api: &Arc<Api<S>>, parts: &Parts, edition: String) -> Result<Response, Stop> {
    early(library(api).await)?;
    let href = href(parts)
        .filter(|h| (1..=1024).contains(&utf16::utf16_len(h)))
        .ok_or(Stop::Fail(Error::Failure("invalid_anchor")));
    let href = early(href)?;
    let reader = signed_in(api, parts, false, true).await?;
    checked_edition(api, &reader, &edition, false).await?;
    let found = in_edition(api, &reader, move |db, user, _| {
        S::ReadingEvidence::ranges_in(db, user, &edition, &href)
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

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;
