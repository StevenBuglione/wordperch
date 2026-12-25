mod audio;
mod books;
mod owner;
pub(super) use owner::chosen_folders;
mod player;
mod shelf;
#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;

use std::sync::Arc;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::Response;
use tokio::sync::{Semaphore, watch};
use wordperch_contract::types::{MusicCapabilities, MusicSource, MusicSources, PluginData, PluginPayer};
use wordperch_music_api::{Access as _, Capabilities, Control, Extra, Failure, List, Plays, Source};
use wordperch_store::Error;

use super::Api;
use super::account::{Call, Private, Stop, finish, ok};
use super::reading::signed_in;
use super::support::error;
use crate::Services;

const MOST_LISTENERS: usize = 64;

#[derive(Debug, Clone)]
pub(super) struct Route {
    display: bool,
    wanted: Wanted,
}

#[derive(Debug, Clone)]
enum Wanted {
    Overview,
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

impl Wanted {
    const fn on_a_display(&self) -> bool {
        !matches!(
            self,
            Self::Overview | Self::Readers(_) | Self::Destinations(_) | Self::Choose(_) | Self::Leave(_)
        )
    }
}

fn administered(method: &Method, rest: &str) -> Option<Wanted> {
    if let Some(source) = rest.strip_prefix("sources/").and_then(|s| s.strip_suffix("/readers")) {
        return (*method == Method::PUT)
            .then(|| super::segment(source).map(Wanted::Readers))
            .flatten();
    }
    (*method == Method::GET && rest.is_empty()).then_some(Wanted::Overview)
}

fn of_source(method: &Method, rest: &str) -> Option<Wanted> {
    let (source, rest) = rest.split_once('/')?;
    let source = super::segment(source)?;
    if let Some(rest) = rest.strip_prefix("items/") {
        let (item, part) = rest.split_once('/').unwrap_or((rest, ""));
        let item = super::segment(item)?;
        return match (method, part) {
            (&Method::GET, "") => Some(Wanted::Item(source, item)),
            (&Method::GET, "artwork") => Some(Wanted::Artwork(source, item)),
            (&Method::GET, "audio") => Some(Wanted::Audio(source, item)),
            _ => None,
        };
    }
    match (method, rest) {
        (&Method::GET, "items") => Some(Wanted::Items(source)),
        (&Method::GET, "player") => Some(Wanted::Playing(source)),
        (&Method::POST, "player") => Some(Wanted::Command(source)),
        (&Method::GET, "destinations") => Some(Wanted::Destinations(source)),
        (&Method::PUT, "destinations") => Some(Wanted::Choose(source)),
        (&Method::DELETE, "destinations") => Some(Wanted::Leave(source)),
        _ => None,
    }
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    let (display, local) = local
        .strip_prefix("display/")
        .map_or((false, local), |rest| (true, rest));
    let wanted = wanted(method, local)?;
    (!display || wanted.on_a_display()).then_some(Route { display, wanted })
}

fn wanted(method: &Method, local: &str) -> Option<Wanted> {
    if let Some(rest) = local.strip_prefix("admin/music") {
        let rest = if rest.is_empty() { rest } else { rest.strip_prefix('/')? };
        return administered(method, rest);
    }
    if let Some(rest) = local.strip_prefix("me/books/") {
        let (book, rest) = rest.split_once('/')?;
        return match (method, rest) {
            (&Method::GET, "music") => super::segment(book).map(Wanted::Book),
            (&Method::PUT, "music") => super::segment(book).map(Wanted::SetBook),
            (&Method::POST, "music/chapter") => super::segment(book).map(Wanted::Chapter),
            _ => None,
        };
    }
    let rest = local.strip_prefix("me/music")?;
    if rest.is_empty() {
        return (*method == Method::GET).then_some(Wanted::Sources);
    }
    of_source(method, rest.strip_prefix('/')?)
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let Route { display, wanted } = route;
    let result = match wanted {
        Wanted::Overview => owner::overview(api).await,
        Wanted::Readers(source) => owner::readers(api, &mut call, source).await,
        Wanted::Sources => sources(api, &call.parts, display).await,
        Wanted::Items(source) => shelf::items(api, &call.parts, display, &source).await,
        Wanted::Item(source, item) => shelf::item(api, &call.parts, display, &source, &item).await,
        Wanted::Artwork(source, item) => shelf::artwork(api, &call.parts, display, &source, &item).await,
        Wanted::Audio(source, item) => audio::track(api, &call.parts, display, &source, &item).await,
        Wanted::Playing(source) => player::playing(api, &call.parts, display, &source).await,
        Wanted::Command(source) => player::command(api, &mut call, display, &source).await,
        Wanted::Destinations(source) => player::destinations(api, &call.parts, &source).await,
        Wanted::Choose(source) => player::choose(api, &mut call, &source).await,
        Wanted::Leave(source) => player::leave(api, &call.parts, &source).await,
        Wanted::Book(book) => books::chosen(api, &call.parts, display, book).await,
        Wanted::SetBook(book) => books::set(api, &mut call, display, book).await,
        Wanted::Chapter(book) => books::follow(api, &mut call, display, book).await,
    };
    Ok(finish(Private::Before, result))
}

#[derive(Debug)]
pub(super) struct State {
    listeners: Arc<Semaphore>,
    access: watch::Sender<()>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            listeners: Arc::new(Semaphore::new(MOST_LISTENERS)),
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

async fn installed<S: Services>(api: &Arc<Api<S>>, reader: Option<&str>) -> Result<Vec<Found>, Stop> {
    let plugins = super::plugins::music(api, reader).await?;
    let found = plugins.into_iter().map(|plugin| Found {
        id: plugin.id,
        name: plugin.name,
        destination: plugin.destination,
        data: plugin.data,
        source: plugin.source,
    });
    Ok(found.collect())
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

async fn asked<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    source: &str,
) -> Result<(String, Found), Stop> {
    let reader = signed_in(api, parts, display, true).await?.grant.id;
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

async fn sources<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display, true).await?;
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
