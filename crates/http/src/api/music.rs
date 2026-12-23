mod audio;
mod books;
mod owner;
mod player;
mod shelf;
#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::Response;
use tokio::sync::{Notify, Semaphore, watch};
use wordperch_contract::types::{MusicCapabilities, MusicSource, MusicSources, PluginData, PluginPayer};
use wordperch_music_api::{Access as _, Capabilities, Control, Extra, Failure, Folders as _, List, OWN, Plays, Source};
use wordperch_store::{Error, now};

use super::Api;
use super::account::{Call, Private, Stop, finish, ok};
use super::diagnostics;
use super::reading::signed_in;
use super::support::error;
use crate::Services;

const MOST_LISTENERS: usize = 64;
const SCAN_FOR: Duration = Duration::from_secs(30);

#[derive(Debug, Clone)]
pub(super) enum Route {
    Overview,
    AddFolder,
    RemoveFolder(String),
    Scan,
    Readers(String),
    Sources,
    Items(String),
    Item(String, String),
    Artwork(String, String),
    Audio(String, String),
    Playing(String),
    Command(String),
    Destinations(String),
    Choose(String),
    Leave(String),
    Book(String),
    SetBook(String),
    Chapter(String),
}

fn administered(method: &Method, rest: &str) -> Option<Route> {
    if let Some(folder) = rest.strip_prefix("folders/") {
        return (*method == Method::DELETE)
            .then(|| super::segment(folder).map(Route::RemoveFolder))
            .flatten();
    }
    if let Some(source) = rest.strip_prefix("sources/").and_then(|s| s.strip_suffix("/readers")) {
        return (*method == Method::PUT)
            .then(|| super::segment(source).map(Route::Readers))
            .flatten();
    }
    match (method, rest) {
        (&Method::GET, "") => Some(Route::Overview),
        (&Method::POST, "folders") => Some(Route::AddFolder),
        (&Method::POST, "scan") => Some(Route::Scan),
        _ => None,
    }
}

fn of_source(method: &Method, rest: &str) -> Option<Route> {
    let (source, rest) = rest.split_once('/')?;
    let source = super::segment(source)?;
    if let Some(rest) = rest.strip_prefix("items/") {
        let (item, part) = rest.split_once('/').unwrap_or((rest, ""));
        let item = super::segment(item)?;
        return match (method, part) {
            (&Method::GET, "") => Some(Route::Item(source, item)),
            (&Method::GET, "artwork") => Some(Route::Artwork(source, item)),
            (&Method::GET, "audio") => Some(Route::Audio(source, item)),
            _ => None,
        };
    }
    match (method, rest) {
        (&Method::GET, "items") => Some(Route::Items(source)),
        (&Method::GET, "player") => Some(Route::Playing(source)),
        (&Method::POST, "player") => Some(Route::Command(source)),
        (&Method::GET, "destinations") => Some(Route::Destinations(source)),
        (&Method::PUT, "destinations") => Some(Route::Choose(source)),
        (&Method::DELETE, "destinations") => Some(Route::Leave(source)),
        _ => None,
    }
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    if let Some(rest) = local.strip_prefix("admin/music") {
        let rest = if rest.is_empty() { rest } else { rest.strip_prefix('/')? };
        return administered(method, rest);
    }
    if let Some(rest) = local.strip_prefix("me/books/") {
        let (book, rest) = rest.split_once('/')?;
        return match (method, rest) {
            (&Method::GET, "music") => super::segment(book).map(Route::Book),
            (&Method::PUT, "music") => super::segment(book).map(Route::SetBook),
            (&Method::POST, "music/chapter") => super::segment(book).map(Route::Chapter),
            _ => None,
        };
    }
    let rest = local.strip_prefix("me/music")?;
    if rest.is_empty() {
        return (*method == Method::GET).then_some(Route::Sources);
    }
    of_source(method, rest.strip_prefix('/')?)
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let result = match route {
        Route::Overview => owner::overview(api, &call.parts).await,
        Route::AddFolder => owner::add(api, &mut call).await,
        Route::RemoveFolder(folder) => owner::remove(api, &call.parts, folder).await,
        Route::Scan => owner::scan(api, &call.parts).await,
        Route::Readers(source) => owner::readers(api, &mut call, source).await,
        Route::Sources => sources(api, &call.parts).await,
        Route::Items(source) => shelf::items(api, &call.parts, &source).await,
        Route::Item(source, item) => shelf::item(api, &call.parts, &source, &item).await,
        Route::Artwork(source, item) => shelf::artwork(api, &call.parts, &source, &item).await,
        Route::Audio(source, item) => audio::track(api, &call.parts, &source, &item).await,
        Route::Playing(source) => player::playing(api, &call.parts, &source).await,
        Route::Command(source) => player::command(api, &mut call, &source).await,
        Route::Destinations(source) => player::destinations(api, &call.parts, &source).await,
        Route::Choose(source) => player::choose(api, &mut call, &source).await,
        Route::Leave(source) => player::leave(api, &call.parts, &source).await,
        Route::Book(book) => books::chosen(api, &call.parts, book).await,
        Route::SetBook(book) => books::set(api, &mut call, book).await,
        Route::Chapter(book) => books::follow(api, &mut call, book).await,
    };
    Ok(finish(Private::Before, result))
}

#[derive(Debug)]
pub(super) struct State {
    own: OnceLock<Arc<dyn Source>>,
    listeners: Arc<Semaphore>,
    look: Arc<Notify>,
    access: watch::Sender<()>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            own: OnceLock::new(),
            listeners: Arc::new(Semaphore::new(MOST_LISTENERS)),
            look: Arc::default(),
            access: watch::Sender::default(),
        }
    }
}

#[derive(Debug, Clone)]
struct Found {
    id: String,
    name: String,
    destination: String,
    data: Option<PluginData>,
    source: Arc<dyn Source>,
}

impl Found {
    fn can(&self) -> Capabilities {
        self.source.capabilities()
    }
}

fn own<S: Services>(api: &Api<S>) -> Result<Found, Stop> {
    let store = api.store()?;
    let source = api
        .music
        .own
        .get_or_init(|| S::Music::source(store, api.config.music.clone()));
    Ok(Found {
        id: OWN.to_owned(),
        name: "Music on this server".to_owned(),
        destination: String::new(),
        data: None,
        source: Arc::clone(source),
    })
}

async fn installed<S: Services>(api: &Arc<Api<S>>, reader: Option<&str>) -> Result<Vec<Found>, Stop> {
    let mut found = vec![own(api)?];
    let plugins = super::plugins::music(api, reader).await?;
    found.extend(plugins.into_iter().filter(|p| p.id != OWN).map(|plugin| Found {
        id: plugin.id,
        name: plugin.name,
        destination: plugin.destination,
        data: plugin.data,
        source: plugin.source,
    }));
    Ok(found)
}

async fn may_use<S: Services>(api: &Arc<Api<S>>, reader: &str, source: &str) -> Result<bool, Stop> {
    let (reader, source) = (reader.to_owned(), source.to_owned());
    Ok(api
        .db(move |store| store.read(|db| S::Music::allowed(db, &reader, &source)))
        .await?)
}

async fn everyone<S: Services>(api: &Arc<Api<S>>, reader: &str) -> Result<Vec<Found>, Stop> {
    let mut allowed = Vec::new();
    for found in installed(api, Some(reader)).await? {
        if may_use(api, reader, &found.id).await? {
            allowed.push(found);
        }
    }
    Ok(allowed)
}

fn no_source() -> Stop {
    Stop::Fail(Error::Failure("music_source_not_found"))
}

async fn one<S: Services>(api: &Arc<Api<S>>, reader: &str, source: &str) -> Result<Found, Stop> {
    if !may_use(api, reader, source).await? {
        return Err(no_source());
    }
    let found = installed(api, Some(reader)).await?;
    found.into_iter().find(|found| found.id == source).ok_or_else(no_source)
}

async fn asked<S: Services>(api: &Arc<Api<S>>, parts: &Parts, source: &str) -> Result<(String, Found), Stop> {
    let reader = signed_in(api, parts, false, true).await?.grant.id;
    let found = one(api, &reader, source).await?;
    Ok((reader, found))
}

const fn action(control: Control) -> &'static str {
    match control {
        Control::Play => "play",
        Control::Pause => "pause",
        Control::Next => "next",
        Control::Previous => "previous",
        Control::Seek => "seek",
        Control::Volume => "volume",
        Control::Repeat => "repeat",
        Control::Shuffle => "shuffle",
    }
}

fn capabilities(can: &Capabilities) -> MusicCapabilities {
    let lists = can.lists.iter().map(|list| match list {
        List::Albums => "albums",
        List::Playlists => "playlists",
        List::Tracks => "tracks",
    });
    MusicCapabilities {
        streams: can.streams(),
        controls: can.plays.contains(&Plays::Controls),
        lists: lists.map(str::to_owned).collect(),
        searches: can.searches,
        artwork: can.has(Extra::Artwork),
        metadata: can.has(Extra::Metadata),
        destinations: can.has(Extra::Destinations),
        actions: can.controls.iter().map(|control| action(*control).to_owned()).collect(),
    }
}

async fn sources<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, false, true).await?;
    let found = everyone(api, &reader.grant.id).await?;
    let sources = found.into_iter().map(|found| MusicSource {
        can: capabilities(&found.can()),
        id: found.id,
        name: found.name,
        destination: found.destination,
        paid_by: found.data.as_ref().map_or(PluginPayer::Nobody, |data| data.paid_by),
        kept: found.data.map(|data| data.kept),
    });
    Ok(ok(&MusicSources {
        sources: sources.collect(),
    }))
}

fn refused(failure: &Failure) -> Stop {
    let status = match failure {
        Failure::NotFound => StatusCode::NOT_FOUND,
        Failure::NotSignedIn | Failure::CannotPlay | Failure::NotSupported | Failure::DestinationGone => {
            StatusCode::CONFLICT
        }
        Failure::Busy(_) => StatusCode::TOO_MANY_REQUESTS,
        Failure::Unreachable => StatusCode::SERVICE_UNAVAILABLE,
        Failure::Failed(_) => StatusCode::BAD_GATEWAY,
    };
    let mut reply = error(status, failure.code());
    if let Failure::Busy(Some(seconds)) = failure {
        reply
            .headers_mut()
            .insert(header::RETRY_AFTER, HeaderValue::from(*seconds));
    }
    Stop::Reply(reply)
}

pub(super) fn start<S: Services>(api: &Arc<Api<S>>) {
    let current = Arc::downgrade(api);
    let look = Arc::clone(&api.music.look);
    tokio::spawn(async move {
        let mut delay = Duration::from_secs(3);
        loop {
            tokio::select! {
                () = tokio::time::sleep(delay) => {}
                () = look.notified() => {}
            }
            let Some(api) = current.upgrade() else {
                return;
            };
            delay = scan(&api).await;
        }
    });
}

async fn scan<S: Services>(api: &Arc<Api<S>>) -> Duration {
    let root = api.config.music.clone();
    let work = api.db(move |store| S::Music::scan(store, &root, SCAN_FOR, now()));
    let scanned = diagnostics::round("music_scan", work).await;
    match scanned {
        Ok(report) if report.remaining > 0 => Duration::from_secs(1),
        Ok(_) => Duration::from_secs(60),
        Err(error) => {
            tracing::warn!(%error, "the music folders could not be read");
            Duration::from_secs(60)
        }
    }
}
