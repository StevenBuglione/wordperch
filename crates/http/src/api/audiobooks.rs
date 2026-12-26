pub(super) mod chapters;
pub(super) mod covers;
mod places;
pub(super) mod scanning;
mod streaming;
#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;

use std::sync::Arc;

use axum::extract::Request;
use axum::http::Method;
use axum::http::request::Parts;
use axum::response::Response;
use rusqlite::Connection;
use tokio::sync::Semaphore;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_audiobooks_api::{self as domain, Asked, Audiobooks as _, Page, Stored};
use wordperch_contract::types::{
    Audiobook, AudiobookChapter, AudiobookDetails, AudiobookList, AudiobookPart, AudiobookPlace, AudiobookState,
};
use wordperch_folders_api::audio::Audio as _;
use wordperch_store::{Error, Result as Kept, now};

use super::Api;
use super::account::{Call, Private, Stop, finish, ok};
use super::catalog::{Reader, native};
use super::reading::{param, signed_in};
use super::support::error;
use crate::Services;

const MOST_LISTENERS: usize = 64;
const PAGE: u32 = 50;
const LARGEST_PAGE: u32 = 200;

#[derive(Debug, Clone)]
pub(super) struct Route {
    display: bool,
    wanted: Wanted,
}

#[derive(Debug, Clone)]
enum Wanted {
    List,
    One(String),
    Cover(String),
    Part(String, Option<u32>),
    Place(String),
    Save(String),
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    let (display, local) = local
        .strip_prefix("display/")
        .map_or((false, local), |rest| (true, rest));
    let rest = local.strip_prefix("me/audiobooks")?;
    let wanted = if rest.is_empty() {
        (*method == Method::GET).then_some(Wanted::List)?
    } else {
        of_one(method, rest.strip_prefix('/')?)?
    };
    Some(Route { display, wanted })
}

fn of_one(method: &Method, rest: &str) -> Option<Wanted> {
    let (audiobook, rest) = rest.split_once('/').unwrap_or((rest, ""));
    let audiobook = super::segment(audiobook)?;
    if let Some(part) = rest.strip_prefix("parts/") {
        let part = super::segment(part)?.parse().ok();
        return (*method == Method::GET).then_some(Wanted::Part(audiobook, part));
    }
    match (method, rest) {
        (&Method::GET, "") => Some(Wanted::One(audiobook)),
        (&Method::GET, "cover") => Some(Wanted::Cover(audiobook)),
        (&Method::GET, "place") => Some(Wanted::Place(audiobook)),
        (&Method::PUT, "place") => Some(Wanted::Save(audiobook)),
        _ => None,
    }
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let Route { display, wanted } = route;
    let result = match wanted {
        Wanted::List => list(api, &call.parts, display).await,
        Wanted::One(id) => one(api, &call.parts, display, id).await,
        Wanted::Cover(id) => covers::cover(api, &call.parts, display, id).await,
        Wanted::Part(id, part) => streaming::part(api, &call.parts, display, id, part).await,
        Wanted::Place(id) => places::place(api, &call.parts, display, id).await,
        Wanted::Save(id) if display => places::save_on_a_tv(api, &mut call, id).await,
        Wanted::Save(id) => places::save(api, &mut call, id).await,
    };
    Ok(finish(Private::Before, result))
}

#[derive(Debug)]
pub(super) struct State {
    listeners: Arc<Semaphore>,
    asked: scanning::Asked,
}

impl Default for State {
    fn default() -> Self {
        Self {
            listeners: Arc::new(Semaphore::new(MOST_LISTENERS)),
            asked: scanning::Asked::default(),
        }
    }
}

pub(super) fn no_audiobook() -> Stop {
    Stop::Reply(error(axum::http::StatusCode::NOT_FOUND, "audiobook_not_found"))
}

fn changed() -> Stop {
    Stop::Reply(error(axum::http::StatusCode::CONFLICT, "audiobook_changed"))
}

fn number(parts: &Parts, name: &str, usual: u32, range: std::ops::RangeInclusive<u32>) -> Result<u32, Stop> {
    let Some(text) = param(parts, name) else {
        return Ok(usual);
    };
    text.parse()
        .ok()
        .filter(|number| range.contains(number))
        .ok_or_else(|| Stop::Reply(error(axum::http::StatusCode::BAD_REQUEST, "invalid_audiobook_request")))
}

pub(super) fn libraries<S: Services>(db: &Connection, reader: &Reader) -> Kept<Vec<String>> {
    if !S::AccountsReader::still_current(db, &reader.grant, &reader.connection, now())? {
        return Err(Error::Failure("sign_in_required"));
    }
    let open = native::open_to::<S>(db, &reader.grant.id, reader.asking.as_deref())?;
    let chosen = reader.key_libraries.as_ref();
    Ok(open
        .into_iter()
        .map(|section| section.id)
        .filter(|id| chosen.is_none_or(|chosen| chosen.contains(id)))
        .collect())
}

pub(super) async fn asking<S: Services, T: Send + 'static>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    ask: impl FnOnce(&Connection, Asked<'_>) -> Kept<T> + Send + 'static,
) -> Result<T, Stop> {
    let reader = reader.clone();
    Ok(api
        .db(move |store| {
            store.read(|db| {
                let libraries = libraries::<S>(db, &reader)?;
                ask(
                    db,
                    Asked {
                        reader: &reader.grant.id,
                        libraries: &libraries,
                    },
                )
            })
        })
        .await?)
}

async fn opened<S: Services>(api: &Arc<Api<S>>, stored: Stored) -> Result<Option<(std::fs::File, String)>, Stop> {
    let files = api.library_files();
    Ok(api
        .db(move |store| {
            let folder = store.read(|db| S::FolderAudio::audio_folder(db, files.job(&stored.connection)))?;
            match S::FolderAudio::audio_file(&folder, &stored.path) {
                Ok(found) => Ok(Some(found)),
                Err(Error::Failure(_)) => Ok(None),
                Err(error) => Err(error),
            }
        })
        .await?)
}

const fn media_type(format: &str) -> &'static str {
    match format.as_bytes() {
        b"mp3" => "audio/mpeg",
        b"m4a" => "audio/mp4",
        b"flac" => "audio/flac",
        b"wav" => "audio/wav",
        b"ogg" => "audio/ogg",
        b"opus" => "audio/ogg; codecs=opus",
        _ => "application/octet-stream",
    }
}

fn shown_place(place: domain::Place) -> AudiobookPlace {
    AudiobookPlace {
        part: place.part,
        at_ms: place.at_ms,
        heard_ms: place.heard_ms,
        revision: place.revision,
        saved_at: place.saved_at,
        saved_by: place.saved_by,
    }
}

fn shown(book: domain::Listed) -> Audiobook {
    Audiobook {
        id: book.id,
        library: book.library,
        title: book.title,
        authors: book.authors,
        series: book.series,
        narrator: book.narrator,
        state: match book.state {
            domain::State::Ready => AudiobookState::Ready,
            domain::State::Protected => AudiobookState::Protected,
            domain::State::Unreadable => AudiobookState::Unreadable,
        },
        length_ms: book.length_ms,
        cover: book.cover,
        added_at: book.added_at,
        place: book.place.map(shown_place),
    }
}

fn shown_chapter(chapter: domain::Chapter) -> AudiobookChapter {
    AudiobookChapter {
        title: chapter.title,
        part: chapter.part,
        start_ms: chapter.start_ms,
        end_ms: chapter.end_ms,
    }
}

async fn list<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display, true).await?;
    let page = Page {
        offset: number(parts, "offset", 0, 0..=u32::MAX)?,
        limit: number(parts, "limit", PAGE, 1..=LARGEST_PAGE)?,
    };
    let (found, total) = asking(api, &reader, move |db, asked| S::Audiobooks::list(db, asked, page)).await?;
    Ok(ok(&AudiobookList {
        audiobooks: found.into_iter().map(shown).collect(),
        total,
    }))
}

async fn one<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool, id: String) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display, true).await?;
    let found = asking(api, &reader, move |db, asked| S::Audiobooks::audiobook(db, asked, &id)).await?;
    let book = found.ok_or_else(no_audiobook)?;
    Ok(ok(&AudiobookDetails {
        audiobook: shown(book.listed),
        about: book.about,
        language: book.language,
        year: book.year,
        left_out: book.left_out,
        version: book.version,
        parts: book
            .parts
            .into_iter()
            .map(|part| AudiobookPart {
                media_type: media_type(&part.format).to_owned(),
                bytes: part.bytes,
                length_ms: part.length_ms,
            })
            .collect(),
        chapters: book.chapters.into_iter().map(shown_chapter).collect(),
    }))
}
