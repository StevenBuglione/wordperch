mod artwork;
mod films;
mod index;
mod links;
mod measure;
mod owner;
mod play;
mod rounds;
mod shown;
mod streaming;
mod subtitles;
#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;
mod watching;
mod wire;

use std::sync::{Arc, Mutex};
use std::time::Instant;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use tokio::sync::Notify;
use wordperch_library_provider_api::AgeLimit;
use wordperch_plugins_api::host::PluginVideo;
use wordperch_store::Error;
use wordperch_video_api::{Ages, Failure, GROWN_UP, Viewer};

use super::Api;
use super::account::{Call, Private, Stop, finish};
use super::catalog::{Reader, combined};
use super::support::error;
use crate::Services;

pub(super) use index::spawn;
use watching::Watch;

#[derive(Debug, Clone)]
pub(super) enum Route {
    Links,
    AddLink,
    ChangeLink(String),
    RemoveLink(String),
    Films,
    Sources,
    Readers(String),
    OfBook { display: bool, book: String },
    Trailers,
    Play { display: bool, work: String },
    Watch(Watch),
    Part(String),
    Subtitles(String),
    SubtitleFile { part: String, track: String },
}

fn administered(method: &Method, rest: &str) -> Option<Route> {
    if let Some(link) = rest.strip_prefix("screen/links/") {
        let link = super::segment(link)?;
        return match *method {
            Method::PUT => Some(Route::ChangeLink(link)),
            Method::DELETE => Some(Route::RemoveLink(link)),
            _ => None,
        };
    }
    if let Some(source) = rest.strip_prefix("video/sources/") {
        let source = super::segment(source.strip_suffix("/readers")?)?;
        return (*method == Method::PUT).then_some(Route::Readers(source));
    }
    match (method, rest) {
        (&Method::GET, "screen/links") => Some(Route::Links),
        (&Method::POST, "screen/links") => Some(Route::AddLink),
        (&Method::GET, "screen/films") => Some(Route::Films),
        (&Method::GET, "video") => Some(Route::Sources),
        _ => None,
    }
}

fn mine(method: &Method, rest: &str, display: bool) -> Option<Route> {
    if let Some(book) = rest
        .strip_prefix("books/")
        .and_then(|rest| rest.strip_suffix("/screen"))
    {
        let book = super::segment(book)?;
        return (*method == Method::GET).then_some(Route::OfBook { display, book });
    }
    if let Some(work) = rest
        .strip_prefix("video/works/")
        .and_then(|rest| rest.strip_suffix("/play"))
    {
        let work = super::segment(work)?;
        return (*method == Method::POST).then_some(Route::Play { display, work });
    }
    if display && *method == Method::GET && rest == "video/trailers" {
        return Some(Route::Trailers);
    }
    watching::route(method, rest, display).map(Route::Watch)
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    if let Some(rest) = local.strip_prefix("admin/") {
        return administered(method, rest);
    }
    if let Some(part) = local.strip_prefix("play/") {
        if let Some((part, track)) = part.split_once("/subtitles/") {
            let (part, track) = (super::segment(part)?, super::segment(track)?);
            return (*method == Method::GET).then_some(Route::SubtitleFile { part, track });
        }
        if let Some(part) = part.strip_suffix("/subtitles") {
            let part = super::segment(part)?;
            return (*method == Method::GET).then_some(Route::Subtitles(part));
        }
        let part = super::segment(part)?;
        return (*method == Method::GET).then_some(Route::Part(part));
    }
    match local.strip_prefix("display/me/") {
        Some(rest) => mine(method, rest, true),
        None => mine(method, local.strip_prefix("me/")?, false),
    }
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let result = match route {
        Route::Links => links::shown(api, &call.parts).await,
        Route::AddLink => links::add(api, &mut call).await,
        Route::ChangeLink(link) => links::change(api, &mut call, link).await,
        Route::RemoveLink(link) => links::remove(api, &call.parts, link).await,
        Route::Films => links::films(api, &call.parts).await,
        Route::Sources => owner::sources(api, &call.parts).await,
        Route::Readers(source) => owner::readers(api, &mut call, source).await,
        Route::OfBook { display, book } => shown::of_book(api, &call.parts, display, &book).await,
        Route::Trailers => shown::trailers(api, &call.parts).await,
        Route::Play { display, work } => play::start(api, &mut call, display, work).await,
        Route::Watch(route) => watching::serve(api, &mut call, route).await,
        Route::Part(part) => streaming::part(api, &call.parts, &part).await,
        Route::Subtitles(part) => subtitles::whole(api, &call.parts, &part).await,
        Route::SubtitleFile { part, track } => subtitles::file(api, &call.parts, &part, &track).await,
    };
    Ok(finish(Private::Before, result))
}

#[derive(Debug, Default)]
pub(super) struct State {
    playing: play::Playing,
    pictures: artwork::Kept,
    look: Arc<Notify>,
    missed: Mutex<Option<Instant>>,
}

fn invalid() -> Stop {
    Stop::Reply(error(StatusCode::BAD_REQUEST, "invalid_screen_request"))
}

fn not_found() -> Stop {
    Stop::Fail(Error::Failure("video_not_found"))
}

fn stopped(failure: &Failure) -> Stop {
    Stop::Fail(Error::Failure(match failure {
        Failure::NotFound => "video_not_found",
        Failure::NotAllowed => "video_not_allowed",
        Failure::NotSignedIn => "video_not_signed_in",
        Failure::CannotPlay(_) => "video_cannot_play",
        Failure::Busy(_) | Failure::Unreachable | Failure::Failed(_) => "video_unreachable",
    }))
}

pub(super) fn soon<S: Services>(api: &Api<S>) {
    api.screen.look.notify_one();
}

async fn installed<S: Services>(api: &Arc<Api<S>>, reader: Option<&str>) -> Result<Vec<PluginVideo>, Stop> {
    super::plugins::video(api, reader).await
}

const fn below(limit: AgeLimit) -> u8 {
    match limit.rating {
        i32::MIN..=4 => 1,
        5..=7 => 11,
        8 => 14,
        9 => 16,
        10 | 11 => GROWN_UP,
        12.. => GROWN_UP + 1,
    }
}

fn ages(limit: Option<AgeLimit>, display: bool) -> Option<Ages> {
    let own = limit.map(|limit| Ages {
        below: below(limit),
        unknown: false,
    });
    if !display {
        return own;
    }
    let own = own.unwrap_or(Ages {
        below: GROWN_UP,
        unknown: true,
    });
    Some(Ages {
        below: own.below.min(GROWN_UP),
        ..own
    })
}

#[derive(Debug, Clone)]
struct Watcher {
    reader: String,
    sources: Vec<String>,
    ages: Option<Ages>,
    shared: bool,
}

impl Watcher {
    fn viewer(&self) -> Viewer<'_> {
        Viewer {
            reader: &self.reader,
            sources: &self.sources,
            ages: self.ages,
            shared: self.shared,
        }
    }

    async fn of<S: Services>(api: &Arc<Api<S>>, reader: &Reader, display: bool) -> Result<Self, Stop> {
        let mut watcher = Self::unlimited(api, reader).await?;
        watcher.shared = display;
        if !watcher.sources.is_empty() {
            watcher.ages = ages(combined(api, reader).await?.age, display);
        }
        Ok(watcher)
    }

    async fn unlimited<S: Services>(api: &Arc<Api<S>>, reader: &Reader) -> Result<Self, Stop> {
        let found = installed(api, Some(&reader.grant.id)).await?;
        Ok(Self {
            reader: reader.grant.id.clone(),
            sources: found.into_iter().map(|plugin| plugin.id).collect(),
            ages: None,
            shared: false,
        })
    }
}

fn required(parts: &Parts, name: &str) -> Result<String, Stop> {
    let found = super::support::query(&parts.uri, name).filter(|value| !value.is_empty() && value.len() <= 200);
    found.ok_or_else(invalid)
}
